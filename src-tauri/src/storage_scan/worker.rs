//! The scanner thread (SPEC-0018 §3.8): background QoS, no dataless
//! materialisation, cache load, the planner loop, one scan per request (the
//! channel is drained after each scan), publish into `AppState`, cache save.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(target_os = "macos")]
use std::sync::mpsc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "macos")]
use objc2_app_kit::NSWorkspace;
#[cfg(target_os = "macos")]
use objc2_foundation::NSString;
use tauri::{AppHandle, Manager};

use super::cadence::{self, Action, Trigger};
#[cfg(not(target_os = "macos"))]
use super::os::{forbid_materialisation, set_background_qos};
use super::run::{self, ScanOptions};
use super::walk::{Awake, Limits, thread_cpu};
use super::{CategoryStatus, RescanWhy, ScanConfig, ScanMsg, ScanReport, cache, snapshots};
use crate::privacy::{self, BlockedPlace, FdaState};
use crate::sampler::ThermalState;
use crate::settings::apply::SettingsState;
use crate::state::{self, SharedAppState};

// `sys/resource.h` values missing from `libc`.
#[cfg(target_os = "macos")]
const IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES: libc::c_int = 3;
#[cfg(target_os = "macos")]
const IOPOL_SCOPE_THREAD: libc::c_int = 1;
#[cfg(target_os = "macos")]
const IOPOL_MATERIALIZE_DATALESS_FILES_OFF: libc::c_int = 1;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn setiopolicy_np(iotype: libc::c_int, scope: libc::c_int, policy: libc::c_int) -> libc::c_int;
}

/// Moves the calling thread to the background QoS class. Returns the rc.
#[cfg(target_os = "macos")]
pub fn set_background_qos() -> i32 {
    // SAFETY: only changes the calling thread's own QoS class.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_BACKGROUND, 0) }
}

/// No metadata read on this thread can make a file provider download anything.
#[cfg(target_os = "macos")]
pub fn forbid_materialisation() -> i32 {
    // SAFETY: plain integer arguments; affects only the calling thread.
    unsafe {
        setiopolicy_np(
            IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES,
            IOPOL_SCOPE_THREAD,
            IOPOL_MATERIALIZE_DATALESS_FILES_OFF,
        )
    }
}

/// Heat always defers a daily scan; `ThermalState` has no ordering.
pub fn is_hot(thermal: ThermalState) -> bool {
    matches!(thermal, ThermalState::Serious | ThermalState::Critical)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A finished scan body.
pub struct Finished {
    pub report: ScanReport,
    pub blocked: Vec<BlockedPlace>,
    pub downloads_denied: bool,
    pub mounts_skipped: u32,
    /// The real probe, logged as `probed=` when a fake FDA is set.
    pub probed: Option<FdaState>,
}

/// What the loop needs from the world (a fake in tests).
pub trait Env {
    fn since_launch(&self) -> Duration;
    fn now_unix(&self) -> u64;
    fn launch_delay(&self) -> Duration;
    /// The scan body; `Err` (or a panic) is a failed attempt.
    fn scan(&mut self, trigger: Trigger) -> Result<Finished, String>;
    /// The report and the ids of its blocked places (SPEC-0019).
    fn save(&mut self, report: &ScanReport, blocked: &[cache::BlockedUnit]);
}

/// The planner loop; returns when the channel is gone.
pub fn run_loop(shared: &SharedAppState, rx: &Receiver<ScanMsg>, env: &mut impl Env) {
    loop {
        let (last, low_power, hot) = {
            let s = state::lock(shared);
            let (low, hot) = s
                .latest
                .as_ref()
                .map_or((false, false), |l| (l.low_power, is_hot(l.thermal)));
            (s.storage_scan.last_attempt_unix, low, hot)
        };
        let action = cadence::next_action_with(
            env.launch_delay(),
            env.now_unix(),
            env.since_launch(),
            last,
            false,
            low_power,
            hot,
        );
        match action {
            Action::Scan(trigger) => scan_chain(shared, rx, env, trigger),
            Action::Wait(wait) => match rx.recv_timeout(wait) {
                Ok(ScanMsg::Rescan(_)) => scan_chain(shared, rx, env, Trigger::OnDemand),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            },
        }
    }
}

/// One scan, then one more for each owed `AccessChanged`.
fn scan_chain(
    shared: &SharedAppState,
    rx: &Receiver<ScanMsg>,
    env: &mut impl Env,
    trigger: Trigger,
) {
    let mut again = run_once(shared, rx, env, trigger);
    while again {
        again = run_once(shared, rx, env, Trigger::OnDemand);
    }
}

/// Runs one attempt and publishes it; `true` when an `AccessChanged` scan is owed.
pub fn run_once(
    shared: &SharedAppState,
    rx: &Receiver<ScanMsg>,
    env: &mut impl Env,
    trigger: Trigger,
) -> bool {
    state::lock(shared).storage_scan.running = true;
    let result = match catch_unwind(AssertUnwindSafe(|| env.scan(trigger))) {
        Ok(r) => r,
        Err(_) => Err("scan panicked".into()),
    };
    let now_unix = env.now_unix();
    let mut owed = false;
    let finished = {
        let mut s = state::lock(shared);
        let scan = &mut s.storage_scan;
        scan.running = false;
        scan.last_finished = Some(Instant::now());
        scan.last_attempt_unix = Some(now_unix);
        scan.last_failed = result.is_err();
        owed |= std::mem::take(&mut scan.rerun);
        match result {
            Ok(fin) => {
                let report = Arc::new(fin.report);
                let units = cache::blocked_units(&fin.blocked);
                s.storage_scan.report = Some(Arc::clone(&report));
                s.access.blocked = Some(fin.blocked);
                if fin.downloads_denied {
                    s.access.downloads_denied = true;
                }
                Some((report, units, fin.mounts_skipped, fin.probed))
            }
            Err(e) => {
                drop(s);
                log::error!("scan: {trigger:?} failed ({e}); keeping the previous result");
                None
            }
        }
    };
    // Queued `User` requests are answered by the scan that just ended.
    while let Ok(ScanMsg::Rescan(why)) = rx.try_recv() {
        owed |= why == RescanWhy::AccessChanged;
    }
    if let Some((report, units, mounts, probed)) = finished {
        env.save(&report, &units);
        log_done(trigger, &report, mounts, probed);
    }
    owed
}

fn log_done(trigger: Trigger, r: &ScanReport, mounts: u32, probed: Option<FdaState>) {
    let count = |st: CategoryStatus| r.categories.iter().filter(|c| c.status == st).count();
    let probed = probed
        .map(|p| format!(", probed={p:?}"))
        .unwrap_or_default();
    log::info!(
        "scan: {trigger:?} done in {} ms, cpu {} ms, fullDiskAccess={}, {} categories, {} blocked, {} partial, {} mount points skipped{probed}",
        r.duration_ms,
        r.cpu_ms,
        r.full_disk_access,
        r.categories.len(),
        count(CategoryStatus::Blocked),
        count(CategoryStatus::Partial),
        mounts,
    );
}

/// Launch Services knows Docker Desktop (main thread, no file access).
#[cfg(target_os = "macos")]
fn docker_installed(app: &AppHandle) -> bool {
    let (tx, rx) = mpsc::channel();
    let queued = app.run_on_main_thread(move || {
        let id = NSString::from_str("com.docker.docker");
        let _ = tx.send(
            NSWorkspace::sharedWorkspace()
                .URLForApplicationWithBundleIdentifier(&id)
                .is_some(),
        );
    });
    queued.is_ok() && rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
}

/// Without Docker its folder is missing, which gives no row (SPEC-0034 §3.5).
#[cfg(not(target_os = "macos"))]
fn docker_installed(_app: &AppHandle) -> bool {
    true
}

/// The production environment.
struct Live {
    app: AppHandle,
    config: ScanConfig,
    home: Option<PathBuf>,
    cache: Option<PathBuf>,
    launched: Instant,
}

impl Env for Live {
    fn since_launch(&self) -> Duration {
        self.launched.elapsed()
    }
    fn now_unix(&self) -> u64 {
        unix_now()
    }
    fn launch_delay(&self) -> Duration {
        self.config.launch_delay.unwrap_or(cadence::LAUNCH_DELAY)
    }
    fn scan(&mut self, _trigger: Trigger) -> Result<Finished, String> {
        let home = self.home.clone().ok_or("no home directory")?;
        let (start, cpu_start) = (Awake::now(), thread_cpu());
        let real = privacy::refresh(&self.app, privacy::Trigger::BeforeScan);
        // A denial allowed since in System Settings is lifted before the gate.
        privacy::hooks::recheck_downloads(&self.app);
        let shared = self.app.state::<SharedAppState>();
        let denied = state::lock(&shared).access.downloads_denied;
        // SPEC-0019 §3.7: both opt-ins are read at the start of each scan.
        let prefs = self.app.state::<SettingsState>().view().settings;
        let ctx = privacy::access_context(
            &home,
            real,
            prefs.scan_downloads,
            denied,
            self.config.fake_fda,
        );
        let opts = ScanOptions {
            node_modules: prefs.scan_node_modules || self.config.node_modules,
            docker_installed: docker_installed(&self.app),
            limits: Limits::default(),
        };
        let out = run::scan(&ctx, &opts);
        let local_snapshots = snapshots::local_snapshots();
        let report = ScanReport {
            scanned_at_unix: unix_now(),
            duration_ms: u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
            cpu_ms: u64::try_from(thread_cpu().saturating_sub(cpu_start).as_millis())
                .unwrap_or(u64::MAX),
            full_disk_access: ctx.fda == FdaState::Granted,
            categories: out.categories,
            local_snapshots,
        };
        Ok(Finished {
            report,
            blocked: out.blocked,
            downloads_denied: out.downloads_denied,
            mounts_skipped: out.mounts_skipped,
            probed: self.config.fake_fda.map(|_| real),
        })
    }
    fn save(&mut self, report: &ScanReport, blocked: &[cache::BlockedUnit]) {
        if let Some(path) = &self.cache
            && let Err(e) = cache::save(path, report, blocked)
        {
            log::error!("scan: cache not saved ({e})");
        }
    }
}

/// Puts the cached report (with rebuilt paths) and its blocked places (with
/// rebuilt roots) into `AppState`; the planner's `last` becomes its
/// `scanned_at_unix`. Without the places the FDA row would stay hidden until
/// the next daily scan (SPEC-0019 code review fix).
pub fn load_cache_into(shared: &SharedAppState, path: &Path, home: &Path) {
    let Some(cached) = cache::load(path) else {
        return;
    };
    let mut report = cached.report;
    cache::rebuild_paths(&mut report, home);
    let mut s = state::lock(shared);
    s.storage_scan.last_attempt_unix = Some(report.scanned_at_unix);
    s.storage_scan.report = Some(Arc::new(report));
    if let Some(units) = cached.blocked {
        s.access.blocked = Some(cache::blocked_places(&units, home));
    }
    drop(s);
    log::info!("scan: cached report loaded");
}

/// The thread body.
pub fn run(app: AppHandle, rx: Receiver<ScanMsg>, config: ScanConfig) {
    let rc = set_background_qos();
    if rc != 0 {
        log::error!("scan: could not set background QoS (rc {rc})");
    }
    if forbid_materialisation() != 0 {
        #[cfg(target_os = "macos")]
        log::warn!("scan: setiopolicy_np failed; dataless files are still skipped");
        // SPEC-0034 §3.7: reading a cloud file would download it.
        #[cfg(not(target_os = "macos"))]
        {
            log::error!("scan: cloud files look like local ones; no scan");
            return;
        }
    }
    let home = config.home.clone().or_else(privacy::real_home);
    // SPEC-0019 §3.6: blocked roots are shown relative to this home.
    state::lock(&app.state::<SharedAppState>()).access.scan_home = home.clone();
    #[cfg(target_os = "linux")]
    {
        let links = crate::links::detect();
        state::lock(&app.state::<SharedAppState>()).access.links = Some(links);
    }
    let cache = cache::path(
        crate::local_state_dir(&app).map_err(|e| e.to_string()),
        config.cache.clone(),
    );
    if let (Some(path), Some(home)) = (&cache, &home) {
        load_cache_into(&app.state::<SharedAppState>(), path, home);
    }
    let mut env = Live {
        app: app.clone(),
        config,
        home,
        cache,
        launched: Instant::now(),
    };
    let shared = app.state::<SharedAppState>();
    run_loop(&shared, &rx, &mut env);
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod tests;
