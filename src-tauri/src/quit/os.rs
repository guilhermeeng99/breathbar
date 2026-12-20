//! The OS side of a quit (SPEC-0014 §3.6): the target filter
//! (`proc_pidinfo`), signals (`kill`) and `NSRunningApplication` on the main
//! thread. The only file that may signal or force-terminate a process.

use std::mem::MaybeUninit;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::NSRunningApplication;
use tauri::AppHandle;

use super::plan::gui_match;

/// The fields of `proc_bsdinfo` the filter reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BsdInfo {
    pub status: u32,
    pub start_secs: u64,
    pub uid: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcState {
    Alive,
    /// Exited, a zombie, or the pid now names another process.
    Gone,
    /// Another user's process (§3.6).
    NotOwned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Term,
    Kill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KillResult {
    Delivered,
    /// `ESRCH`.
    Gone,
    /// `EPERM` (or another errno).
    NotOwned,
}

/// The main-thread job's input: classify `pids` and terminate the GUI ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiJob {
    pub key: String,
    pub bundle_path: PathBuf,
    pub pids: Vec<i32>,
    pub force: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiOutcome {
    /// The pids that are the app's own `NSRunningApplication` instances.
    pub gui: Vec<i32>,
    /// `terminate()`/`forceTerminate()` calls that returned true.
    pub acted: usize,
}

/// The job did not run within 2 s (or could not be queued).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainThreadTimeout;

/// The filter (each pid, at plan time, on refresh, before each escalation).
pub trait ProcOs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState;
    fn kill(&self, pid: i32, signal: Signal) -> KillResult;
}

/// Adds the AppKit job; tests use a fake classifier.
pub trait QuitOs: ProcOs {
    fn gui(&self, job: GuiJob) -> Result<GuiOutcome, MainThreadTimeout>;
}

/// §3.6, pure: `None` = `proc_pidinfo` failed (gone).
pub fn filter(info: Option<BsdInfo>, start_secs: u64, uid: u32) -> ProcState {
    match info {
        None => ProcState::Gone,
        Some(i) if i.status == libc::SZOMB || i.start_secs != start_secs => ProcState::Gone,
        Some(i) if i.uid != uid => ProcState::NotOwned,
        Some(_) => ProcState::Alive,
    }
}

/// `proc_pidinfo(PROC_PIDTBSDINFO)`.
pub fn bsd_info(pid: i32) -> Option<BsdInfo> {
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: `info` is a zeroed, writable proc_bsdinfo and `size` is its
    // exact size, the buffer the PROC_PIDTBSDINFO flavour fills.
    let n = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if n != size {
        return None;
    }
    // SAFETY: the kernel filled all `size` bytes (and it was zeroed before).
    let info = unsafe { info.assume_init() };
    Some(BsdInfo {
        status: info.pbi_status,
        start_secs: info.pbi_start_tvsec,
        uid: info.pbi_uid,
    })
}

/// The real filter and signals; no AppKit (usable from any thread).
#[derive(Clone, Copy, Debug, Default)]
pub struct SysProcs;

impl ProcOs for SysProcs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        if pid <= 1 {
            return ProcState::NotOwned;
        }
        // SAFETY: getuid has no preconditions and cannot fail.
        let uid = unsafe { libc::getuid() };
        filter(bsd_info(pid), start_secs, uid)
    }

    fn kill(&self, pid: i32, signal: Signal) -> KillResult {
        if pid <= 1 {
            return KillResult::NotOwned;
        }
        let sig = match signal {
            Signal::Term => libc::SIGTERM,
            Signal::Kill => libc::SIGKILL,
        };
        // SAFETY: kill takes any pid and signal number; pid > 1 rules out
        // process groups (0, negative) and launchd.
        if unsafe { libc::kill(pid, sig) } == 0 {
            return KillResult::Delivered;
        }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => KillResult::Gone,
            _ => KillResult::NotOwned,
        }
    }
}

/// `SysProcs` plus the main-thread `NSRunningApplication` job.
#[derive(Clone)]
pub struct AppOs {
    pub app: AppHandle,
}

impl ProcOs for AppOs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        SysProcs.state(pid, start_secs)
    }

    fn kill(&self, pid: i32, signal: Signal) -> KillResult {
        SysProcs.kill(pid, signal)
    }
}

impl QuitOs for AppOs {
    fn gui(&self, job: GuiJob) -> Result<GuiOutcome, MainThreadTimeout> {
        if MainThreadMarker::new().is_some() {
            return Ok(run_gui_job(&job));
        }
        run_gated(
            |f| {
                self.app
                    .run_on_main_thread(f)
                    .map_err(|_| MainThreadTimeout)
            },
            move || run_gui_job(&job),
            MAIN_THREAD_WAIT,
        )
    }
}

/// How long the command waits for the main thread to start the job (§3.6 step 4).
pub const MAIN_THREAD_WAIT: Duration = Duration::from_secs(2);

const PENDING: u8 = 0;
const RUNNING: u8 = 1;
const CANCELLED: u8 = 2;

/// Queues `job` with `queue` and waits up to `wait` for it to start. On
/// timeout the job is cancelled before it starts: a late job does nothing,
/// so `Err(MainThreadTimeout)` always means no AppKit call was made. Once
/// the job has started, the wait lasts until it ends.
pub fn run_gated<T: Send + 'static>(
    queue: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<(), MainThreadTimeout>,
    job: impl FnOnce() -> T + Send + 'static,
    wait: Duration,
) -> Result<T, MainThreadTimeout> {
    let gate = Arc::new(AtomicU8::new(PENDING));
    let (tx, rx) = mpsc::channel();
    let job_gate = Arc::clone(&gate);
    queue(Box::new(move || {
        let start =
            job_gate.compare_exchange(PENDING, RUNNING, Ordering::AcqRel, Ordering::Acquire);
        if start.is_ok() {
            let _ = tx.send(job());
        }
    }))?;
    match rx.recv_timeout(wait) {
        Ok(out) => Ok(out),
        Err(_) => {
            let cancel =
                gate.compare_exchange(PENDING, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
            if cancel.is_ok() {
                return Err(MainThreadTimeout);
            }
            // The job won the race and is running: its result is the answer.
            rx.recv().map_err(|_| MainThreadTimeout)
        }
    }
}

/// Main thread only (AGENTS.md): classify each pid, then `terminate()` or
/// `forceTerminate()` the app's own instances.
fn run_gui_job(job: &GuiJob) -> GuiOutcome {
    let mut out = GuiOutcome::default();
    for &pid in &job.pids {
        let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) else {
            continue;
        };
        let id = app.bundleIdentifier().map(|s| s.to_string());
        let url = app
            .bundleURL()
            .and_then(|u| u.path())
            .map(|p| PathBuf::from(p.to_string()));
        if !gui_match(&job.key, &job.bundle_path, id.as_deref(), url.as_deref()) {
            continue;
        }
        out.gui.push(pid);
        let acted = if job.force {
            app.forceTerminate()
        } else {
            app.terminate()
        };
        out.acted += usize::from(acted);
    }
    out
}

/// Re-checks each GUI pid with its recorded start time immediately before
/// `SIGKILL` (§3.4 escalation). Returns how many were signalled.
pub fn escalate(os: &impl ProcOs, targets: &[super::plan::Target]) -> usize {
    targets
        .iter()
        .filter(|t| os.state(t.pid, t.start_secs) == ProcState::Alive)
        .filter(|t| os.kill(t.pid, Signal::Kill) == KillResult::Delivered)
        .count()
}
