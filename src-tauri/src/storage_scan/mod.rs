//! The category scanner (SPEC-0018): a background-QoS thread that, once a day
//! and on request, measures the known heavy places with `getattrlistbulk`,
//! asking `privacy::gate` before every path syscall. Results live in
//! `AppState.storage_scan` and a path-free cache file. No UI, no command here:
//! SPEC-0020 owns the DTO and `rescan_storage`, SPEC-0019 the FDA flow.

pub mod cache;
pub mod cadence;
pub mod catalog;
#[cfg(any(test, target_os = "linux"))]
pub mod catalog_linux;
#[cfg(any(test, target_os = "windows"))]
pub mod catalog_windows;
pub mod entry;
pub mod node_modules;
#[cfg(not(target_os = "macos"))]
#[cfg_attr(target_os = "windows", path = "os_windows.rs")]
#[cfg_attr(target_os = "linux", path = "os_linux.rs")]
pub mod os;
#[cfg(target_os = "macos")]
pub mod parse;
#[cfg(any(test, target_os = "windows"))]
pub mod parse_windows;
#[cfg(not(target_os = "macos"))]
#[cfg_attr(target_os = "windows", path = "reader_windows.rs")]
#[cfg_attr(target_os = "linux", path = "reader_linux.rs")]
mod reader;
pub mod run;
pub mod snapshots;
pub mod tally;
pub mod walk;
pub mod worker;

#[cfg(all(test, target_os = "windows"))]
mod cloud_tests;
#[cfg(all(test, not(target_os = "macos")))]
mod live_ci;
#[cfg(all(test, target_os = "macos"))]
mod live_tests;
#[cfg(all(test, target_os = "macos"))]
mod nofollow_tests;
#[cfg(all(test, not(target_os = "macos")))]
pub mod reader_tests;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::privacy::BlockReason;
use crate::state::{self, SharedAppState};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CategoryId {
    Trash,
    Downloads,
    AppCaches,
    Xcode,
    PackageCaches,
    Docker,
    DeviceBackups,
    MailMessages,
    NodeModules,
    // Only Windows and Linux have the last four (SPEC-0034 §3.5).
    SystemUpdates,
    Wsl,
    SandboxedApps,
    SystemLogs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PartId {
    DerivedData,
    Archives,
    DeviceSupport,
    Simulators,
    Npm,
    Yarn,
    Pnpm,
    Bun,
    Cargo,
    Gradle,
    Maven,
    Pip,
    Go,
    Homebrew,
    CocoaPods,
    MailData,
    MessagesAttachments,
    // Only Windows and Linux have the last three (SPEC-0034 §3.5).
    Nuget,
    Uv,
    VisualStudio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CategoryStatus {
    Measured,
    Partial,
    Blocked,
    Skipped,
}

/// SPEC-0020's reveal input. In memory only, never cached (NFR-4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasuredPath {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryResult {
    pub id: CategoryId,
    pub status: CategoryStatus,
    /// Allocated bytes; 0 when Blocked/Skipped.
    pub bytes: u64,
    /// Directories below a root that could not be read (any open error, or
    /// not `Open` in `gate`).
    pub unreadable_dirs: u32,
    /// Some only when `status == Blocked`.
    pub blocked_reason: Option<BlockReason>,
    /// Only for multi-part categories, bytes > 0.
    pub parts: Vec<(PartId, u64)>,
    /// `NodeModules` only, else 0.
    pub node_modules_dirs: u32,
    #[serde(skip)]
    pub paths: Vec<MeasuredPath>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    /// Wall clock when the scan finished.
    pub scanned_at_unix: u64,
    /// Awake wall time.
    pub duration_ms: u64,
    /// Thread CPU time.
    pub cpu_ms: u64,
    /// `AccessContext.fda == Granted` for this scan.
    pub full_disk_access: bool,
    /// Catalog order; absent ones omitted.
    pub categories: Vec<CategoryResult>,
    /// `None`: tmutil failed.
    pub local_snapshots: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct ScanState {
    /// Last good report; kept while running and after a failure.
    pub report: Option<Arc<ScanReport>>,
    /// Requested or in progress.
    pub running: bool,
    /// One `AccessChanged` scan owed after the current one.
    pub rerun: bool,
    /// End of the last attempt, good or failed.
    pub last_attempt_unix: Option<u64>,
    /// The last attempt produced no report.
    pub last_failed: bool,
    /// For `TooSoon` (monotonic).
    pub last_finished: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RescanOutcome {
    Started,
    AlreadyRunning,
    TooSoon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RescanWhy {
    /// SPEC-0020's `rescan_storage`.
    User,
    /// SPEC-0019: FDA changed, or the Downloads / `node_modules` opt-in.
    AccessChanged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanMsg {
    Rescan(RescanWhy),
}

/// A `User` request this soon after a finished scan is `TooSoon`.
pub const MIN_USER_INTERVAL: Duration = Duration::from_secs(60);

/// Managed state: the way into the scanner thread.
pub struct ScannerHandle {
    tx: Sender<ScanMsg>,
}

/// The pure core of `request_rescan`, run under one `AppState` lock: the flag
/// it sets is the guard, so two quick calls cannot both start a scan.
pub fn decide(s: &mut ScanState, why: RescanWhy, now: Instant) -> RescanOutcome {
    if s.running {
        if why == RescanWhy::AccessChanged {
            s.rerun = true;
        }
        return RescanOutcome::AlreadyRunning;
    }
    let recent = s
        .last_finished
        .is_some_and(|t| now.saturating_duration_since(t) < MIN_USER_INTERVAL);
    if why == RescanWhy::User && recent {
        return RescanOutcome::TooSoon;
    }
    s.running = true;
    RescanOutcome::Started
}

/// Asks the scanner for a scan (SPEC-0020's `rescan_storage` with `User`,
/// SPEC-0019's access-change hooks with `AccessChanged`).
pub fn request_rescan(app: &AppHandle, why: RescanWhy) -> RescanOutcome {
    let shared = app.state::<SharedAppState>();
    let outcome = decide(&mut state::lock(&shared).storage_scan, why, Instant::now());
    if outcome != RescanOutcome::Started {
        return outcome;
    }
    let sent = app
        .try_state::<ScannerHandle>()
        .is_some_and(|h| h.tx.send(ScanMsg::Rescan(why)).is_ok());
    if sent {
        return RescanOutcome::Started;
    }
    state::lock(&shared).storage_scan.running = false;
    log::error!("scan: scanner thread is gone, {why:?} request dropped");
    RescanOutcome::TooSoon
}

/// Debug-only overrides (SPEC-0018 §3.10), read once in `setup`. Release
/// builds always use `default()`.
#[derive(Clone, Debug, Default)]
pub struct ScanConfig {
    pub home: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub launch_delay: Option<Duration>,
    pub node_modules: bool,
    pub fake_fda: Option<crate::privacy::FakeFda>,
}

#[cfg(debug_assertions)]
impl ScanConfig {
    /// `BREATHBAR_SCAN_HOME`, `BREATHBAR_SCAN_CACHE`, `BREATHBAR_SCAN_DELAY_SECS`,
    /// `BREATHBAR_SCAN_NODE_MODULES=1` and SPEC-0019's `BREATHBAR_FAKE_FDA`.
    pub fn from_env() -> Self {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
        let home = var("BREATHBAR_SCAN_HOME").map(PathBuf::from);
        let fake_fda = std::env::var("BREATHBAR_FAKE_FDA").ok().and_then(|v| {
            let parsed = crate::privacy::parse_fake_fda(&v);
            if parsed.is_none() {
                log::warn!("privacy: BREATHBAR_FAKE_FDA ignored (expected granted|denied|unknown)");
            }
            parsed.map(|value| crate::privacy::FakeFda {
                value,
                fixture_home: home.is_some(),
            })
        });
        let config = Self {
            cache: var("BREATHBAR_SCAN_CACHE").map(PathBuf::from),
            launch_delay: std::env::var("BREATHBAR_SCAN_DELAY_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .map(Duration::from_secs),
            node_modules: std::env::var("BREATHBAR_SCAN_NODE_MODULES").is_ok_and(|v| v == "1"),
            home,
            fake_fda,
        };
        if config.home.is_some() || config.cache.is_some() || config.fake_fda.is_some() {
            log::warn!(
                "scan: debug overrides active (home={}, cache={}, fakeFda={:?})",
                config.home.is_some(),
                config.cache.is_some(),
                config.fake_fda.map(|f| f.value)
            );
        }
        config
    }
}

/// Starts the `breathbar-scanner` thread and manages `ScannerHandle`. Called
/// in `setup` after `sampler::spawn`. The thread is never joined.
pub fn spawn(app: &AppHandle, config: ScanConfig) -> std::io::Result<()> {
    let (tx, rx) = mpsc::channel();
    let thread_app = app.clone();
    std::thread::Builder::new()
        .name("breathbar-scanner".into())
        .spawn(move || worker::run(thread_app, rx, config))?;
    app.manage(ScannerHandle { tx });
    Ok(())
}
