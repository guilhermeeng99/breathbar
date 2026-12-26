//! The neutral part of `os` (SPEC-0014 §3.6): what a quit asks of the system,
//! the gate of the main-thread job and the escalation. It signals nothing
//! itself: only an `os` file implements `ProcOs::kill`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use super::plan::Target;

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // SPEC-0032 answers it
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

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // SPEC-0032 answers it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KillResult {
    Delivered,
    /// `ESRCH`.
    Gone,
    /// `EPERM` (or another errno).
    NotOwned,
}

/// The main-thread job's input: classify `pids` and terminate the GUI ones.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // SPEC-0032 reads it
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
    /// Terminate and force-terminate calls that returned true.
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

const PENDING: u8 = 0;
const RUNNING: u8 = 1;
const CANCELLED: u8 = 2;

/// Queues `job` with `queue` and waits up to `wait` for it to start. On
/// timeout the job is cancelled before it starts: a late job does nothing,
/// so `Err(MainThreadTimeout)` always means no AppKit call was made. Once
/// the job has started, the wait lasts until it ends.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only AppKit needs the main thread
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

/// Re-checks each GUI pid with its recorded start time immediately before
/// `SIGKILL` (§3.4 escalation). Returns how many were signalled.
pub fn escalate(os: &impl ProcOs, targets: &[Target]) -> usize {
    targets
        .iter()
        .filter(|t| os.state(t.pid, t.start_secs) == ProcState::Alive)
        .filter(|t| os.kill(t.pid, Signal::Kill) == KillResult::Delivered)
        .count()
}
