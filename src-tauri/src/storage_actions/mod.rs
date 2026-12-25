//! The storage section's two commands (SPEC-0020 §3.4, §3.5):
//! `reveal_in_finder { category }` (Show in Finder, by category id only: Rust
//! looks the paths up in the latest good scan, its allow-list) and
//! `rescan_storage` (Check again, around SPEC-0018's `request_rescan`).
//! Revealing only selects or opens a folder in Finder; nothing is opened with
//! another app, run, moved or deleted (FR-34 is out of scope).

pub mod reveal_plan;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "macos")]
use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2_app_kit::NSWorkspace;
#[cfg(target_os = "macos")]
use objc2_foundation::{NSArray, NSString, NSURL};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

#[cfg(target_os = "macos")]
use self::reveal_plan::RevealPlan;
use self::reveal_plan::{PathKind, PlanOutcome, lstat_kind, reveal_plan};
#[cfg(not(target_os = "macos"))]
use crate::links::show as show_in_finder;
use crate::panel::{self, HideReason};
use crate::panel_dto::storage_scan::CategoryIdDto;
use crate::panel_feed::PanelFixture;
use crate::privacy::{self, AccessContext, fda};
use crate::settings::apply::SettingsState;
use crate::state::{self, SharedAppState};
use crate::storage_scan::{self, CategoryStatus, RescanOutcome, RescanWhy, ScanReport};
use crate::system_links::{OpenError, on_main_sync};

/// Why a reveal failed; serialised as a word for the WebView.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RevealError {
    /// No result, the category is not measured there, or no path may be
    /// touched now (fixture mode always).
    NotScanned,
    /// Every allowed path is gone, a symlink, or outside the home.
    Gone,
    /// Finder refused a folder.
    NotOpened,
    /// The main thread did not run the AppKit calls within 2 s.
    MainThreadUnavailable,
}

impl From<OpenError> for RevealError {
    fn from(e: OpenError) -> Self {
        match e {
            OpenError::NotOpened => Self::NotOpened,
            OpenError::MainThreadUnavailable => Self::MainThreadUnavailable,
        }
    }
}

/// `rescan_storage`'s answer: Rust's wall clock right before the request,
/// comparable with `StorageScanDto.lastAttemptUnix`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RescanAck {
    pub started_at_unix: u64,
    pub outcome: RescanOutcome,
}

/// The plan for `category`, pure apart from `exists` (§3.4). Fixture mode,
/// no result, the count-only row, a category not measured in `report`, or no
/// context → `NotScanned`, and `exists` is never called.
pub fn plan_for(
    fixture: bool,
    report: Option<&ScanReport>,
    category: CategoryIdDto,
    ctx: Option<&AccessContext>,
    exists: impl Fn(&Path) -> PathKind,
) -> PlanOutcome {
    if fixture {
        return PlanOutcome::NotScanned;
    }
    let (Some(report), Some(id), Some(ctx)) = (report, category.scan_id(), ctx) else {
        return PlanOutcome::NotScanned;
    };
    let measured = report.categories.iter().find(|c| {
        c.id == id && matches!(c.status, CategoryStatus::Measured | CategoryStatus::Partial)
    });
    match measured {
        Some(c) => reveal_plan(&c.paths, ctx, exists),
        None => PlanOutcome::NotScanned,
    }
}

/// Fixture mode answers `tooSoon` and sends nothing to the scanner.
pub fn rescan_outcome(fixture: bool, request: impl FnOnce() -> RescanOutcome) -> RescanOutcome {
    if fixture {
        RescanOutcome::TooSoon
    } else {
        request()
    }
}

/// Main thread only: selects `plan.select` in their parents' windows, then
/// opens each dot-named folder. `false` when a path is not UTF-8 or Finder
/// refused a folder.
#[cfg(target_os = "macos")]
fn show_in_finder(plan: &RevealPlan) -> bool {
    let workspace = NSWorkspace::sharedWorkspace();
    let mut ok = true;
    if !plan.select.is_empty() {
        let urls: Vec<Retained<NSURL>> = plan
            .select
            .iter()
            .filter_map(|p| {
                let s = p.to_str();
                ok &= s.is_some();
                s.map(|s| NSURL::fileURLWithPath(&NSString::from_str(s)))
            })
            .collect();
        if !urls.is_empty() {
            workspace.activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&urls));
        }
    }
    for folder in &plan.open_folders {
        ok &= folder.to_str().is_some_and(|s| {
            workspace.selectFile_inFileViewerRootedAtPath(None, &NSString::from_str(s))
        });
    }
    ok
}

fn fixture_mode(app: &AppHandle) -> bool {
    app.try_state::<PanelFixture>()
        .is_some_and(|f| f.0.is_some())
}

/// The current context for a reveal (§3.4): FDA re-probed now on the real
/// home (open + close, no byte read), the scanner's home, `scanDownloads`
/// from the settings and `downloads_denied` from `AccessState`.
fn current_context(app: &AppHandle, scan_home: Option<PathBuf>) -> Option<AccessContext> {
    let shared = app.state::<SharedAppState>();
    let (denied, fake) = {
        let s = state::lock(&shared);
        (s.access.downloads_denied, s.access.fake)
    };
    let real_home = privacy::real_home()?;
    let real = fda::probe(&real_home, &fda::RealOpener);
    let home = scan_home.unwrap_or(real_home);
    let downloads = app
        .try_state::<SettingsState>()
        .is_some_and(|s| s.view().settings.scan_downloads);
    Some(privacy::access_context(
        &home, real, downloads, denied, fake,
    ))
}

fn reveal(
    app: &AppHandle,
    shared: &SharedAppState,
    category: CategoryIdDto,
) -> Result<(), RevealError> {
    if fixture_mode(app) {
        return Err(RevealError::NotScanned);
    }
    // Brief lock: an `Arc` clone and the home, nothing else.
    let (report, scan_home) = {
        let s = state::lock(shared);
        (s.storage_scan.report.clone(), s.access.scan_home.clone())
    };
    let ctx = current_context(app, scan_home);
    let plan = match plan_for(false, report.as_deref(), category, ctx.as_ref(), lstat_kind) {
        PlanOutcome::Plan(plan) => plan,
        PlanOutcome::NotScanned => return Err(RevealError::NotScanned),
        PlanOutcome::Gone => return Err(RevealError::Gone),
    };
    let (paths, windows) = (plan.paths(), plan.windows());
    let shown = on_main_sync(app, move || show_in_finder(&plan))?;
    if !shown {
        return Err(RevealError::NotOpened);
    }
    log::info!("reveal: {category:?} {paths} path(s), {windows} window(s)");
    Ok(())
}

/// "Mostrar no Finder" on one row. The argument is an enum: no path, URL or
/// pattern ever comes from the WebView.
#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub fn reveal_in_finder(
    app: AppHandle,
    state: State<'_, SharedAppState>,
    category: CategoryIdDto,
) -> Result<(), RevealError> {
    let result = reveal(&app, &state, category);
    match result {
        // SPEC-0012: Finder comes forward; no `NSApp.hide`, no click guard.
        Ok(()) => panel::hide(&app, HideReason::Handoff),
        Err(err) => log::error!("reveal: {category:?} failed ({err:?})"),
    }
    result
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// "Verificar de novo": exactly the scan SPEC-0018 configures (never a wider
/// scope). Never fails; the panel stays open.
#[tauri::command]
pub fn rescan_storage(app: AppHandle) -> RescanAck {
    let started_at_unix = unix_now();
    let outcome = rescan_outcome(fixture_mode(&app), || {
        storage_scan::request_rescan(&app, RescanWhy::User)
    });
    log::info!("storage_scan: user request ({outcome:?})");
    RescanAck {
        started_at_unix,
        outcome,
    }
}
