//! The process snapshot (SPEC-0005): every process, its `phys_footprint` and
//! CPU, grouped into the apps the user knows. Runs on the sampler thread only.

mod aggregate;
#[cfg(any(test, target_os = "linux"))]
mod apps_linux;
#[cfg(any(test, not(target_os = "macos")))]
mod assemble;
#[cfg(any(test, target_os = "linux"))]
mod below_linux;
#[cfg(target_os = "macos")]
mod bundle;
#[cfg(any(test, target_os = "linux"))]
mod classify_linux;
#[cfg(any(test, target_os = "windows"))]
mod classify_windows;
#[cfg(any(test, target_os = "linux"))]
mod desktop_linux;
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[cfg_attr(target_os = "windows", path = "ffi_windows.rs")]
mod ffi;
#[cfg(target_os = "macos")]
mod group;
pub mod hosts;
#[cfg(any(test, target_os = "linux"))]
mod hosts_linux;
#[cfg(any(test, target_os = "windows"))]
mod hosts_windows;
#[cfg(any(test, target_os = "linux"))]
mod install_linux;
#[cfg(any(test, target_os = "windows"))]
mod install_windows;
#[cfg(any(test, target_os = "linux"))]
mod known_linux;
#[cfg(target_os = "windows")]
mod names_windows;
#[cfg(any(test, target_os = "windows"))]
mod nt_windows;
#[cfg(target_os = "windows")]
mod owner_windows;
pub mod paths;
#[cfg(any(test, not(target_os = "macos")))]
mod place;
#[cfg(any(test, target_os = "linux"))]
mod procfs_linux;
#[cfg(any(test, not(target_os = "macos")))]
mod runtime;
#[cfg(not(target_os = "macos"))]
#[cfg_attr(target_os = "windows", path = "sampler_windows.rs")]
#[cfg_attr(target_os = "linux", path = "sampler_linux.rs")]
mod sampler;
#[cfg(any(test, target_os = "linux"))]
mod started_linux;
#[cfg(any(test, target_os = "linux"))]
pub mod system_names_linux;
#[cfg(any(test, target_os = "windows"))]
pub mod system_names_windows;
#[cfg(any(test, target_os = "linux"))]
mod units_linux;

#[cfg(all(test, not(target_os = "macos")))]
#[cfg_attr(target_os = "windows", path = "live_ci_windows.rs")]
#[cfg_attr(target_os = "linux", path = "live_ci_linux.rs")]
mod live_ci;
#[cfg(all(test, target_os = "macos"))]
mod live_tests;
#[cfg(all(test, target_os = "macos"))]
mod tests;

#[cfg(target_os = "macos")]
use std::collections::{HashMap, HashSet};
#[cfg(target_os = "macos")]
use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

#[cfg(target_os = "macos")]
use self::aggregate::Responsible;
use self::aggregate::{Footprint, RawProc};
#[cfg(target_os = "macos")]
use self::bundle::BundleCache;
// Quit checks a process again before it acts (SPEC-0032 §3.9).
#[cfg(target_os = "windows")]
pub use self::ffi::ours;
#[cfg(target_os = "linux")]
pub use self::procfs_linux::{stat, uid};
#[cfg(not(target_os = "macos"))]
pub use self::sampler::ProcessSampler;
use crate::health::causes::PRESENCE_NAMES;
use crate::sampler::worker::ProcessRunner;

// Read by SPEC-0006 (tooltip), SPEC-0007 and SPEC-0011; M1 only stores it.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct ProcessSnapshot {
    pub at: Instant,
    /// Every readable app, sorted (§3.4 step 5).
    pub apps: Vec<AppUsage>,
    /// max(0, used − Σ readable footprints); a lower bound (§6).
    pub system_bucket_bytes: u64,
    pub readable_count: usize,
    /// EPERM or another error, not ESRCH.
    pub unreadable_count: usize,
    /// For CPU in one-core units (SPEC-0007 §3.6).
    pub logical_cpus: u32,
    /// Unreadable processes whose `proc_pidpath` file name is in
    /// `health::causes::PRESENCE_NAMES`, sorted by pid (SPEC-0007 §3.7).
    pub present_system: Vec<(i32, String)>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct AppUsage {
    /// Bundle id (lower-case), `bundle:`, `exe:`, `name:` or `own:` + `exe:`/`name:`.
    pub key: String,
    pub name: String,
    pub bundle_id: Option<String>,
    pub bundle_path: Option<PathBuf>,
    /// Ascending.
    pub pids: Vec<i32>,
    /// Σ `phys_footprint` of `pids`.
    pub memory_bytes: u64,
    /// Σ cpu_raw / logical CPUs, 0..=100.
    pub cpu_pct: f32,
    /// Terminal/IDE exception (§3.5); true ⇔ key starts with "own:".
    pub own_row: bool,
    /// One entry per pid of `pids` (SPEC-0011 §3.2, FR-15), sorted by
    /// `memory_bytes` desc, `cpu_pct` desc, `pid` asc.
    pub processes: Vec<ProcUsage>,
}

/// One readable process of an app row (SPEC-0011 §3.2).
#[derive(Clone, Debug, PartialEq)]
pub struct ProcUsage {
    pub pid: i32,
    /// File name of `proc_pidpath`, else sysinfo `name()`.
    pub name: String,
    /// `phys_footprint`.
    pub memory_bytes: u64,
    /// cpu_raw / logical CPUs, 0..=100 of the whole Mac.
    pub cpu_pct: f32,
    /// sysinfo `start_time()` = `proc_bsdinfo.pbi_start_tvsec` (SPEC-0014 §3.2):
    /// the pid-reuse guard of a quit.
    pub start_secs: u64,
    /// Joined this app row through the terminal/IDE exception (SPEC-0005
    /// §3.4 step 3): a process the app did not launch.
    pub via_host: bool,
    /// `RawProc.ppid`; tells a GUI pid's descendants apart (SPEC-0014 §3.4).
    pub ppid: Option<i32>,
    /// The executable is `<row's bundle_path>/Contents/MacOS/<file>`: a
    /// predicted GUI pid (SPEC-0014 §3.2).
    pub main_exe: bool,
}

// Consumers arrive with SPEC-0006 (tooltip), SPEC-0007 and SPEC-0011.
#[allow(dead_code)]
impl ProcessSnapshot {
    pub fn top_by_memory(&self, n: usize) -> &[AppUsage] {
        &self.apps[..n.min(self.apps.len())]
    }

    pub fn top_by_cpu(&self, n: usize) -> Vec<&AppUsage> {
        let mut apps: Vec<&AppUsage> = self.apps.iter().collect();
        apps.sort_by(|a, b| aggregate::by_cpu(a, b));
        apps.truncate(n);
        apps
    }

    pub fn readable_cpu_pct(&self) -> f32 {
        self.apps.iter().map(|a| a.cpu_pct).sum()
    }
}

#[cfg(target_os = "macos")]
#[derive(Debug)]
pub enum ProcessError {
    System(sysinfo::Error),
    CpuCount(std::io::Error),
}

#[cfg(target_os = "macos")]
impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::System(e) => write!(f, "sysinfo System::new failed: {e}"),
            Self::CpuCount(e) => write!(f, "logical CPU count unavailable: {e}"),
        }
    }
}

/// Unreadable processes named in `PRESENCE_NAMES`, by pid.
fn present_system(procs: &[RawProc]) -> Vec<(i32, String)> {
    let mut out: Vec<(i32, String)> = procs
        .iter()
        .filter(|p| p.footprint == Footprint::Unreadable)
        .filter_map(|p| {
            #[cfg(target_os = "macos")]
            let name = paths::file_name(p.path.as_deref()?);
            #[cfg(not(target_os = "macos"))]
            let name = presence_name(p);
            PRESENCE_NAMES
                .contains(&name.as_str())
                .then_some((p.pid, name))
        })
        .collect();
    out.sort_unstable();
    out
}

/// Off macOS a refused path still has a name (SPEC-0032 §3.1). Windows file
/// names have no case, so its presence names are lower case.
#[cfg(not(target_os = "macos"))]
fn presence_name(p: &RawProc) -> String {
    let path = p.path.as_deref();
    let name = path.map_or_else(|| p.name.clone(), paths::file_name);
    if cfg!(target_os = "windows") {
        name.to_lowercase()
    } else {
        name
    }
}

/// Cached per `(pid, start_time)`; a reused pid has a new start time. `path`
/// is re-read on every refresh of a readable pid, since exec keeps both.
#[cfg(target_os = "macos")]
struct PidMeta {
    start: u64,
    path: Option<PathBuf>,
    responsible: Responsible,
    cpu_ms: u64,
    at: Instant,
    last_raw: f32,
    /// False until the first CPU reading is stored.
    seen: bool,
}

#[cfg(target_os = "macos")]
pub struct ProcessSampler {
    system: System,
    pid_meta: HashMap<i32, PidMeta>,
    bundles: BundleCache,
    logical_cpus: u32,
    last_refresh: Option<Instant>,
}

/// CPU deltas under 200 ms are mostly rounding.
#[cfg(target_os = "macos")]
const REFRESH_GUARD: Duration = sysinfo::MINIMUM_CPU_UPDATE_INTERVAL;
/// The same, where sysinfo is not a dependency (SPEC-0032 §3.1).
#[cfg(not(target_os = "macos"))]
const REFRESH_GUARD: Duration = Duration::from_millis(200);

/// Refresh guard (§3.3 step 1).
pub fn should_refresh(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.saturating_duration_since(last) >= REFRESH_GUARD)
}

/// CPU of one process since the previous refresh; 100 = one full core.
pub fn cpu_raw(prev: Option<(u64, Instant)>, now_ms: u64, now: Instant) -> f32 {
    let Some((prev_ms, at)) = prev else {
        return 0.0;
    };
    let elapsed = now.saturating_duration_since(at).as_secs_f64() * 1000.0;
    if elapsed <= 0.0 {
        return 0.0;
    }
    (now_ms.saturating_sub(prev_ms) as f64 / elapsed * 100.0) as f32
}

#[cfg(target_os = "macos")]
impl ProcessSampler {
    /// Creates the sampler and runs the priming refresh (steps 2–5, no snapshot).
    pub fn new() -> Result<Self, ProcessError> {
        let system = System::new().map_err(ProcessError::System)?;
        let logical_cpus = ffi::logical_cpus().map_err(ProcessError::CpuCount)?;
        let mut sampler = Self {
            system,
            pid_meta: HashMap::new(),
            bundles: BundleCache::default(),
            logical_cpus,
            last_refresh: None,
        };
        sampler.collect();
        Ok(sampler)
    }

    #[allow(dead_code)] // the scheduler's START_DELAY (1 s) already exceeds prime + 250 ms
    pub fn primed_at(&self) -> Instant {
        self.last_refresh.unwrap_or_else(Instant::now)
    }

    /// Steps 1–7. `None` when refused by the 200 ms guard.
    pub fn refresh(&mut self, used_bytes: u64) -> Option<ProcessSnapshot> {
        if !should_refresh(self.last_refresh, Instant::now()) {
            return None;
        }
        let started = Instant::now();
        let procs = self.collect();
        let (apps, totals) = group::group(&procs, used_bytes, self.logical_cpus, &mut self.bundles);
        let snapshot = ProcessSnapshot {
            at: started,
            apps,
            system_bucket_bytes: totals.system_bucket_bytes,
            readable_count: totals.readable_count,
            unreadable_count: totals.unreadable_count,
            logical_cpus: self.logical_cpus,
            present_system: present_system(&procs),
        };
        log::debug!(
            "processes: refreshed apps={} readable={} unreadable={} took={}ms",
            snapshot.apps.len(),
            snapshot.readable_count,
            snapshot.unreadable_count,
            started.elapsed().as_millis()
        );
        Some(snapshot)
    }

    /// Steps 2–5: enumerate, read footprints, per-pid metadata, CPU deltas.
    fn collect(&mut self) -> Vec<RawProc> {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu(),
        );
        let now = Instant::now();
        self.last_refresh = Some(now);
        let mut procs = Vec::with_capacity(self.system.processes().len());
        for (pid, proc_) in self.system.processes() {
            let pid = pid.as_u32() as i32;
            let start = proc_.start_time();
            let footprint = ffi::footprint(pid);
            let meta = self
                .pid_meta
                .entry(pid)
                .and_modify(|m| {
                    if m.start != start {
                        *m = PidMeta::fresh(pid, start, now);
                    } else if matches!(footprint, Footprint::Read(_)) {
                        // exec() keeps the pid and start time but swaps the
                        // image (xpcproxy, shims, `exec "$@"`): re-read the
                        // path. The responsible pid survives exec, so it stays.
                        m.path = ffi::pid_path(pid);
                    }
                })
                .or_insert_with(|| PidMeta::fresh(pid, start, now));
            let cpu_ms = proc_.accumulated_cpu_time();
            // A fresh entry (first sight, reused pid) has no previous reading.
            let prev = meta.seen.then_some((meta.cpu_ms, meta.at));
            let raw = match footprint {
                Footprint::Read(_) => cpu_raw(prev, cpu_ms, now),
                Footprint::Unreadable | Footprint::Gone => 0.0,
            };
            (meta.cpu_ms, meta.at, meta.last_raw, meta.seen) = (cpu_ms, now, raw, true);
            procs.push(RawProc {
                pid,
                start,
                ppid: proc_.parent().map(|p| p.as_u32() as i32),
                path: meta.path.clone(),
                responsible: meta.responsible,
                footprint,
                cpu_raw: raw,
                name: proc_.name().to_string_lossy().into_owned(),
            });
        }
        let live: HashSet<i32> = procs.iter().map(|p| p.pid).collect();
        self.pid_meta.retain(|pid, _| live.contains(pid));
        // A responsible pid outside the enumeration (born since): its path only.
        let missing: HashSet<i32> = procs
            .iter()
            .filter_map(|p| match p.responsible {
                Responsible::Pid(r) if !live.contains(&r) => Some(r),
                _ => None,
            })
            .collect();
        procs.extend(missing.into_iter().map(|pid| RawProc {
            pid,
            start: 0,
            ppid: None,
            path: ffi::pid_path(pid),
            responsible: Responsible::Unknown,
            footprint: Footprint::Gone,
            cpu_raw: 0.0,
            name: String::new(),
        }));
        procs
    }
}

#[cfg(target_os = "macos")]
impl PidMeta {
    /// First sight (or a reused pid): no previous CPU time, so the first reading is 0.
    fn fresh(pid: i32, start: u64, now: Instant) -> Self {
        Self {
            start,
            path: ffi::pid_path(pid),
            responsible: ffi::responsible_pid(pid),
            cpu_ms: 0,
            at: now,
            last_raw: 0.0,
            seen: false,
        }
    }
}

/// The SPEC-0004 worker's process job. `None` when `new()` failed (logged).
impl ProcessRunner for Option<ProcessSampler> {
    fn refresh(&mut self, used_bytes: u64) -> Option<ProcessSnapshot> {
        self.as_mut()?.refresh(used_bytes)
    }
}

/// Creates the sampler for the worker; on `Err` logs at `error!` and returns
/// `None`, so `AppState.processes` stays `None` (documented degradation).
pub fn start() -> Option<ProcessSampler> {
    match ProcessSampler::new() {
        Ok(sampler) => Some(sampler),
        Err(e) => {
            log::error!("processes: disabled: {e}");
            None
        }
    }
}

/// AC-4.
#[cfg(test)]
mod unit_tests {
    use std::time::{Duration, Instant};

    use super::{cpu_raw, should_refresh};

    #[test]
    fn should_refresh_guard() {
        let t0 = Instant::now();
        assert!(should_refresh(None, t0));
        assert!(!should_refresh(Some(t0), t0 + Duration::from_millis(199)));
        assert!(should_refresh(Some(t0), t0 + Duration::from_millis(200)));
    }

    #[test]
    fn cpu_raw_arithmetic() {
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_millis(2000);
        assert!((cpu_raw(Some((5_000, t0)), 6_000, t1) - 50.0).abs() < 1e-4);
        assert_eq!(cpu_raw(Some((5_000, t0)), 5_000, t1), 0.0);
        assert_eq!(cpu_raw(None, 5_000, t1), 0.0);
        assert_eq!(cpu_raw(Some((5_000, t0)), 4_000, t1), 0.0);
        assert_eq!(cpu_raw(Some((5_000, t0)), 6_000, t0), 0.0);
    }
}
