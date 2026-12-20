//! Privacy (SPEC-0019 is the contract owner): the Full Disk Access state, the
//! path gate the scanner asks before every syscall, and the access context.
//! SPEC-0018 merges first and writes the minimal part of SPEC-0019 §3.3–§3.4
//! that the scanner needs; SPEC-0019 adds the launch/panel triggers, publish
//! on change, `awaiting_grant`, the Downloads opt-in, commands and UI.

pub mod fda;
pub mod gate;
pub mod nofollow;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub use gate::{classify_root_errno, gate};

use crate::state::{self, SharedAppState};
use crate::storage_scan::{CategoryId, PartId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FdaState {
    Granted,
    Denied,
    /// Never `Granted` before a probe; treated like `Denied`.
    #[default]
    Unknown,
}

/// `Skip`: never touched, never reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Open,
    Blocked(BlockReason),
    Skip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BlockReason {
    FullDiskAccess,
    DownloadsNotAllowed,
    DownloadsDenied,
    System,
}

/// Built only by `access_context`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessContext {
    pub home: PathBuf,
    pub fda: FdaState,
    pub scan_downloads: bool,
    pub downloads_denied: bool,
}

/// One per SPEC-0018 catalog unit `(category, part)` whose root was refused.
/// Kept in `AppState` only: never cached, never logged above `debug`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedPlace {
    pub category: CategoryId,
    pub part: Option<PartId>,
    pub root: PathBuf,
    pub reason: BlockReason,
}

/// The minimal access state (SPEC-0019 adds `awaiting_grant`).
#[derive(Clone, Debug, Default)]
pub struct AccessState {
    pub fda: FdaState,
    pub checked_at: Option<Instant>,
    pub downloads_denied: bool,
    /// `None` until SPEC-0018's first scan.
    pub blocked: Option<Vec<BlockedPlace>>,
}

/// Why a probe runs. SPEC-0019 adds `Launch` and `PanelShown`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    BeforeScan,
}

/// The debug-only `BREATHBAR_FAKE_FDA` override (never built in release).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FakeFda {
    pub value: FdaState,
    /// SPEC-0018's `BREATHBAR_SCAN_HOME` is set (a fixture tree).
    pub fixture_home: bool,
}

/// `granted|denied|unknown`; anything else is `None`.
pub fn parse_fake_fda(text: &str) -> Option<FdaState> {
    match text {
        "granted" => Some(FdaState::Granted),
        "denied" => Some(FdaState::Denied),
        "unknown" => Some(FdaState::Unknown),
        _ => None,
    }
}

/// Every `AccessContext` comes from here. The fake can only narrow on the real
/// home: `denied`/`unknown` are honoured anywhere, `granted` only with a
/// fixture home (else the real value is used and one `warn!` logged).
pub fn access_context(
    home: &Path,
    real: FdaState,
    scan_downloads: bool,
    downloads_denied: bool,
    fake: Option<FakeFda>,
) -> AccessContext {
    let fda = match fake {
        None => real,
        Some(FakeFda {
            value: FdaState::Granted,
            fixture_home: false,
        }) => {
            log::warn!("privacy: BREATHBAR_FAKE_FDA=granted ignored on the real home");
            real
        }
        Some(f) => f.value,
    };
    AccessContext {
        home: home.to_path_buf(),
        fda,
        scan_downloads,
        downloads_denied,
    }
}

/// The real home (`NSHomeDirectory`), `None` when empty.
pub fn real_home() -> Option<PathBuf> {
    let home = objc2_foundation::NSHomeDirectory().to_string();
    (!home.is_empty()).then(|| PathBuf::from(home))
}

/// Probes on the caller's thread, stores the result and returns it. On a
/// change it logs one line (SPEC-0019 adds the publish and rescan).
pub fn refresh(app: &AppHandle, why: Trigger) -> FdaState {
    let Some(home) = real_home() else {
        log::error!("privacy: no home directory, fda unknown");
        return FdaState::Unknown;
    };
    refresh_with(&app.state::<SharedAppState>(), &home, &fda::RealOpener, why)
}

/// The testable core of `refresh`.
pub fn refresh_with(
    shared: &SharedAppState,
    home: &Path,
    opener: &dyn fda::Opener,
    why: Trigger,
) -> FdaState {
    let new = fda::probe(home, opener);
    let old = {
        let mut s = state::lock(shared);
        let old = s.access.fda;
        s.access.fda = new;
        s.access.checked_at = Some(Instant::now());
        old
    };
    if old != new {
        log::info!("privacy: fda={new:?} (was {old:?}, {why:?})");
    }
    new
}
