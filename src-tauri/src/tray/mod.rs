//! The status item. SPEC-0002 §3.2: glyph, tooltip, accessibility label, and
//! clicks that toggle the panel (no menu). SPEC-0006 §3.7: after every sampler
//! tick `render` computes a `TrayView` and posts only the changed properties
//! to the main thread. SPEC-0017: modes C and D, coloured title runs. What
//! touches the system's own icon is in `native`.

pub mod glyph;
#[cfg(any(test, target_os = "linux"))]
mod host;
#[cfg(target_os = "linux")]
pub mod host_linux;
#[cfg(not(target_os = "macos"))]
mod menu;
pub mod metric;
#[cfg_attr(target_os = "windows", path = "native_windows.rs")]
#[cfg_attr(target_os = "linux", path = "native_linux.rs")]
pub mod native;
mod palette;
#[cfg(any(test, not(target_os = "macos")))]
mod pixels;
mod publisher;
mod state;
#[cfg(target_os = "macos")]
mod title_style;
#[cfg(any(test, not(target_os = "macos")))]
mod tooltip;
pub mod view;

use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

pub use self::metric::TrayDisplay;
pub use self::publisher::TrayPublisher;
pub use self::state::TrayState;
use self::state::{PostedDiff, accept_diff};
use self::view::{starting_view, tray_view};
use crate::health::{HealthReport, Level};
use crate::i18n::{Catalog, Locale};
use crate::processes::ProcessSnapshot;
use crate::state::{self as app_state, AppState, SharedAppState};

#[cfg(not(target_os = "linux"))]
pub const TRAY_ID: &str = "main";
/// Desktops store what the user chose for an icon under this name.
#[cfg(target_os = "linux")]
pub const TRAY_ID: &str = "breathbar";

/// The texts of the menu that `menu` builds (SPEC-0033 §3.9).
#[cfg(any(test, not(target_os = "macos")))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub const MENU_KEYS: [&str; 3] = ["tray.menu.open", "footer.settings", "panel.quit"];

/// The tray's name in the log; `native` uses it too.
#[cfg(target_os = "macos")]
const LOG_TARGET: &str = module_path!();

/// Managed copy of `BREATHBAR_FORCE_LEVEL`, immutable after `setup`, so the
/// panel feed reads it without a lock (SPEC-0009 §3.2).
#[derive(Clone, Copy, Debug)]
pub struct ForcedLevel(pub Option<Level>);

/// The report the tray and the panel show: forced or real. `processes` is the
/// clone the panel's rows come from, so forced culprits match them. PURE.
pub fn shown_report(
    forced: Option<Level>,
    report: &HealthReport,
    processes: Option<&ProcessSnapshot>,
) -> HealthReport {
    match forced {
        Some(level) => report.forced(level, processes),
        None => report.clone(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderOutcome {
    /// The level rendered (forced or real).
    pub level: Level,
    /// SPEC-0007 §3.10: memory, CPU or thermal not OK, never storage alone.
    pub elevate_processes: bool,
}

/// Called by the publisher after every tick with an UNLOCKED clone of
/// `AppState` and the engine's report. Never blocks: AppKit work is only
/// posted to the main thread.
pub fn render(app: &AppHandle, state: &AppState, report: Option<&HealthReport>) -> RenderOutcome {
    let Some(tray) = app.try_state::<TrayState>() else {
        log::error!("tray: render before TrayState is managed");
        return RenderOutcome {
            level: Level::Ok,
            elevate_processes: false,
        };
    };
    // SPEC-0033 §3.2: the taskbar changed its colour, so draw everything again.
    #[cfg(target_os = "windows")]
    if native::theme_changed() {
        tray.set_last(None);
    }
    let catalog = Catalog::embedded();
    // `tray_view` is pure and takes microseconds: it runs under the lock, so a
    // settings change (`set_prefs`) and a tick are ordered (SPEC-0013 §3.4).
    let shown = match (&state.latest, report) {
        (Some(s), Some(r)) => Some((s, shown_report(tray.forced, r, state.processes.as_ref()))),
        _ => None,
    };
    let step = tray.lock().step(|display, locale| match &shown {
        Some((s, r)) => tray_view(s, r, display, locale, catalog),
        None => starting_view(locale, catalog),
    });
    let reason = shown
        .as_ref()
        .and_then(|(_, r)| r.reasons.first().map(|x| x.kind.name()));
    let outcome = RenderOutcome {
        level: step.level,
        elevate_processes: shown.as_ref().is_some_and(|(_, r)| r.elevate_processes()),
    };
    if let Some(posted) = step.posted {
        if step.old_level != Some(outcome.level) {
            let old = step
                .old_level
                .map_or("none".to_owned(), |l| format!("{l:?}"));
            log::info!(
                "tray: level {old} → {:?} ({})",
                outcome.level,
                reason.unwrap_or("none")
            );
        }
        let handle = app.clone();
        if let Err(e) = app.run_on_main_thread(move || apply(&handle, posted)) {
            log::error!("tray: could not post the update to the main thread: {e}");
            tray.set_last(None);
        }
    }
    outcome
}

/// Runs on the main thread: touches only the changed properties, in the order
/// icon, title (plain, then its colour runs), tooltip, label. On any failure
/// the next tick re-applies all.
fn apply(app: &AppHandle, posted: PostedDiff) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    // Brief lock: a diff computed before a settings change would repaint the
    // old title or language, and `last` already holds the new view.
    if !accept_diff(&state.lock(), &posted) {
        log::debug!("tray: stale diff dropped");
        return;
    }
    let d = posted.diff;
    let styled = matches!(&d.title, Some(Some(t)) if !t.runs.is_empty());
    log::debug!(
        "tray: apply {}{} icon={:?} title={:?} tooltip={:?} label={:?}",
        d.fields(),
        if styled { ",title-style" } else { "" },
        d.icon,
        d.title,
        d.tooltip,
        d.label
    );
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        // Linux without an icon: `host_linux` said so, once.
        if cfg!(not(target_os = "linux")) {
            log::error!("tray: status item not found");
        }
        return state.set_last(None);
    };
    let mut ok = true;
    let mut check = |what: &str, result: tauri::Result<()>| {
        if let Err(e) = result {
            log::error!("tray: setting the {what} failed: {e}");
            ok = false;
        }
    };
    if let Some((g, badge)) = d.icon {
        if let Some(preview) = state.preview {
            log::debug!("tray: icon preview {preview:?} replaces {:?}", (g, badge));
        }
        let (g, badge) = state.preview.unwrap_or((g, badge));
        let (img, template) = native::image(app, g, badge);
        let result = if template {
            tray.set_icon_templated(Some(img))
        } else {
            tray.set_icon(Some(img))
        };
        check("icon", result);
    }
    let probe = d.title.is_some() || d.label.is_some();
    let mut title_ok = true;
    if let Some(title) = d.title {
        title_ok = native::set_title(&tray, title);
    }
    if let Some(tooltip) = d.tooltip {
        check("tooltip", native::set_tooltip(&tray, &tooltip));
    }
    ok &= title_ok;
    if let Some(label) = d.label {
        ok &= native::set_label(&tray, label);
    }
    #[cfg(debug_assertions)]
    if probe {
        native::debug_probes(&tray);
    }
    #[cfg(not(debug_assertions))]
    let _ = probe;
    if !ok {
        state.set_last(None);
    }
}

/// A settings change (SPEC-0013 §3.4): stores the display (mode and metric)
/// and locale, starts a new epoch, and redraws now instead of at the next
/// tick. Called from a command thread, so the redraw is always queued on the
/// main thread. Its `RenderOutcome` is dropped: only the sampler feeds
/// `set_elevated`.
pub fn set_prefs(app: &AppHandle, display: TrayDisplay, locale: Locale) {
    let Some(tray) = app.try_state::<TrayState>() else {
        log::error!("tray: set_prefs before TrayState is managed");
        return;
    };
    #[cfg(not(target_os = "macos"))]
    let other_language = tray.lock().locale != locale;
    tray.lock().set_prefs(display, locale);
    #[cfg(not(target_os = "macos"))]
    if other_language {
        translate_menu(app);
    }
    refresh(app);
}

/// The menu in the language that counts when the main thread gets to it. On
/// error the old one stays.
#[cfg(not(target_os = "macos"))]
fn translate_menu(app: &AppHandle) {
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        let locale = handle.state::<TrayState>().lock().locale;
        let Some(tray) = handle.tray_by_id(TRAY_ID) else {
            return; // Linux without an icon
        };
        if let Err(e) = menu::build(&handle, locale).and_then(|m| tray.set_menu(Some(m))) {
            log::error!("tray: the menu keeps its old language: {e}");
        }
    });
    if let Err(e) = posted {
        log::error!("tray: could not post the menu to the main thread: {e}");
    }
}

/// The screen has another scale: draws the icon again in its new size.
#[cfg(target_os = "windows")]
pub fn redraw(app: &AppHandle) {
    if let Some(tray) = app.try_state::<TrayState>() {
        tray.set_last(None);
        refresh(app);
    }
}

/// Re-renders from an unlocked clone of `AppState`.
fn refresh(app: &AppHandle) {
    let clone = match app.try_state::<SharedAppState>() {
        Some(shared) => app_state::lock(&shared).clone(),
        None => AppState::default(),
    };
    let _ = render(app, &clone, clone.health.as_ref());
}

/// Whether the user can reach the icon (SPEC-0033 §3.6): Windows always has a
/// place for it, a Linux desktop may not.
#[cfg(not(target_os = "macos"))]
pub fn present() -> bool {
    #[cfg(target_os = "linux")]
    let present = host_linux::present();
    #[cfg(target_os = "windows")]
    let present = true;
    present
}

/// Whether nobody could open the panel again once it is hidden (SPEC-0033
/// §3.7): Linux without a session bus has no icon, and no second start finds
/// this one.
#[cfg(not(target_os = "macos"))]
pub fn alone() -> bool {
    #[cfg(target_os = "linux")]
    let alone = host_linux::alone();
    #[cfg(target_os = "windows")]
    let alone = false;
    alone
}

/// Builds the status item with `starting_view` (needs `TrayState` managed).
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<TrayState>();
    let locale = state.lock().locale;
    let start = starting_view(locale, Catalog::embedded());
    let (g, badge) = state.preview.unwrap_or((start.glyph, start.disk_badge));
    let (icon, template) = native::image(app, g, badge);
    let builder = TrayIconBuilder::with_id(TRAY_ID);
    let builder = if template {
        builder.icon_templated(icon)
    } else {
        builder.icon(icon)
    };
    let tray = builder
        .tooltip(&start.tooltip)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| native::on_event(tray.app_handle(), event));
    #[cfg(not(target_os = "macos"))]
    let tray = tray
        .menu(&menu::build(app, locale)?)
        .on_menu_event(|app, event| menu::on_event(app, event.id().as_ref()));
    let tray = tray.build(app)?;
    native::set_label(&tray, start.a11y_label);
    native::after_build(&tray);
    Ok(())
}
