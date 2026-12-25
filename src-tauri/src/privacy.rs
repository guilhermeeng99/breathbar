//! Privacy (SPEC-0019 is the contract owner): the Full Disk Access state, the
//! path gate the scanner asks before every syscall, and the access context.
//! SPEC-0018 wrote the minimal part the scanner needs; `hooks.rs` holds the
//! launch/panel/scan triggers, publish on change, `awaiting_grant`, the
//! Downloads opt-in and the commands (SPEC-0019 §3.4–§3.7).

#[cfg(any(test, not(target_os = "macos")))]
pub mod bases;
#[cfg_attr(not(target_os = "macos"), path = "privacy/fda_other.rs")]
pub mod fda;
#[cfg_attr(not(target_os = "macos"), path = "privacy/gate_other.rs")]
pub mod gate;
#[cfg(all(test, target_os = "macos"))]
mod gate_other;
pub mod hooks;
#[cfg_attr(target_os = "windows", path = "privacy/nofollow_windows.rs")]
#[cfg_attr(target_os = "linux", path = "privacy/nofollow_linux.rs")]
pub mod nofollow;
#[cfg(any(test, not(target_os = "macos")))]
pub mod resolve;

#[cfg(all(test, target_os = "macos"))]
mod hooks_fakes;
#[cfg(all(test, target_os = "macos"))]
mod hooks_optin_tests;
#[cfg(all(test, target_os = "macos"))]
mod hooks_tests;
#[cfg(all(test, not(target_os = "macos")))]
mod other_tests;
#[cfg(all(test, target_os = "macos"))]
mod tests;

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};

#[cfg(not(target_os = "macos"))]
pub use bases::real_home;
pub use gate::{classify_root_errno, gate, inside, root_is_absent, search_gate};
pub use hooks::{note_settings_opened, refresh};

use crate::panel_dto::storage::LinksDto;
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
/// Kept in `AppState`; the cache keeps only its ids (`cache::BlockedUnit`),
/// never the root. Never logged above `debug`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedPlace {
    pub category: CategoryId,
    pub part: Option<PartId>,
    pub root: PathBuf,
    pub reason: BlockReason,
}

/// In `AppState` (SPEC-0019 §3.4). Nothing is persisted, so a stale
/// `Granted` cannot survive a revoke-and-relaunch.
#[derive(Clone, Debug, Default)]
pub struct AccessState {
    /// The real probe value. Default `Unknown` (never `Granted` before a probe).
    pub fda: FdaState,
    pub checked_at: Option<Instant>,
    /// The Full Disk Access pane was opened in this run and FDA is still not
    /// `Granted`: the row offers "Reabrir o Breathbar".
    pub awaiting_grant: bool,
    pub downloads_denied: bool,
    /// `None` until SPEC-0018's first scan (or a cache with its places).
    pub blocked: Option<Vec<BlockedPlace>>,
    /// The home the blocked roots are below (the scanner's home), for
    /// `display_path`. Set once when the scanner starts.
    pub scan_home: Option<PathBuf>,
    /// The debug-only `BREATHBAR_FAKE_FDA` (always `None` in release builds):
    /// the UI follows it, scan contexts only narrow with it.
    pub fake: Option<FakeFda>,
    /// Which system tools are installed (SPEC-0034 §3.8). `None` on macOS and
    /// Windows, which always have them.
    pub links: Option<LinksDto>,
}

impl AccessState {
    /// The value the UI shows: the fake when set, else the real probe (AC-19).
    pub fn ui_fda(&self) -> FdaState {
        self.fake.map_or(self.fda, |f| f.value)
    }
}

/// Why a probe runs (SPEC-0019 §3.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// In `setup` (background).
    Launch,
    /// From `panel::show`, after `panel:shown` (background).
    PanelShown,
    /// On the scanner thread before each scan (synchronous).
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

/// The context's `fda` for a real probe value and the debug fake, without
/// logging: `denied`/`unknown` win anywhere, `granted` only with a fixture
/// home (else the real value).
pub fn context_fda(real: FdaState, fake: Option<FakeFda>) -> FdaState {
    match fake {
        None
        | Some(FakeFda {
            value: FdaState::Granted,
            fixture_home: false,
        }) => real,
        Some(f) => f.value,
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
    if matches!(
        fake,
        Some(FakeFda {
            value: FdaState::Granted,
            fixture_home: false,
        })
    ) {
        log::warn!("privacy: BREATHBAR_FAKE_FDA=granted ignored on the real home");
    }
    AccessContext {
        home: home.to_path_buf(),
        fda: context_fda(real, fake),
        scan_downloads,
        downloads_denied,
    }
}

/// The real home (`NSHomeDirectory`), `None` when empty.
#[cfg(target_os = "macos")]
pub fn real_home() -> Option<PathBuf> {
    let home = objc2_foundation::NSHomeDirectory().to_string();
    (!home.is_empty()).then(|| PathBuf::from(home))
}
