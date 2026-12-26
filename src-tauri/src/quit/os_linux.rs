//! The OS side of a quit on Linux (SPEC-0032 §3.9). The only file that may
//! end a process there. The types and traits are in `os_types`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

use tauri::AppHandle;

use super::deny_linux::SYSTEM_PIDS;
#[cfg(test)]
pub use super::os_types::run_gated;
pub use super::os_types::{
    GuiJob, GuiOutcome, KillResult, MainThreadTimeout, ProcOs, ProcState, QuitOs, Signal, escalate,
};
use super::state_rules::{self, LinuxFacts};
use crate::{processes, x11};

/// Reads the state of a process, for quits in progress. Never ends one.
#[derive(Clone, Copy, Debug, Default)]
pub struct SysProcs;

impl ProcOs for SysProcs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        open(pid, start_secs).0
    }

    fn kill(&self, _pid: i32, _signal: Signal) -> KillResult {
        KillResult::NotOwned
    }
}

/// The processes that one request opened and may end. A pidfd stays with its
/// process, also when the pid goes to another one, so what `state` checked is
/// what `kill` signals.
#[derive(Default)]
pub struct Opened(RefCell<HashMap<i32, OwnedFd>>);

impl ProcOs for Opened {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        let (state, process) = open(pid, start_secs);
        // The last answer counts: after a "no" there is nothing to signal.
        let mut opened = self.0.borrow_mut();
        match process {
            Some(process) => opened.insert(pid, process),
            None => opened.remove(&pid),
        };
        state
    }

    fn kill(&self, pid: i32, signal: Signal) -> KillResult {
        let opened = self.0.borrow();
        let Some(process) = opened.get(&pid) else {
            return KillResult::NotOwned;
        };
        match send(process, signal) {
            Ok(()) => KillResult::Delivered,
            Err(e) if e.raw_os_error() == Some(libc::ESRCH) => KillResult::Gone,
            Err(e) => {
                log::warn!("quit: a signal was refused: {e}");
                KillResult::NotOwned
            }
        }
    }
}

/// What one request does: it acts only on processes that it opened itself.
pub struct AppOs {
    pub app: AppHandle,
    opened: Opened,
}

impl AppOs {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            opened: Opened::default(),
        }
    }
}

impl ProcOs for AppOs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        self.opened.state(pid, start_secs)
    }

    fn kill(&self, pid: i32, signal: Signal) -> KillResult {
        self.opened.kill(pid, signal)
    }
}

impl QuitOs for AppOs {
    fn gui(&self, job: GuiJob) -> Result<GuiOutcome, MainThreadTimeout> {
        ask_windows(&job)
    }
}

/// `_NET_CLOSE_WINDOW` for each window of `job.pids`, listed now. A force asks
/// nobody: every target is signalled directly.
pub fn ask_windows(job: &GuiJob) -> Result<GuiOutcome, MainThreadTimeout> {
    if job.force {
        return Ok(GuiOutcome::default());
    }
    // "I cannot see the windows" must not become "it has none, so end it".
    let asked = x11::ask_to_close(&job.pids).ok_or_else(|| {
        log::warn!("quit: the X server did not list its windows");
        MainThreadTimeout
    })?;
    Ok(state_rules::outcome(asked))
}

/// Opens the process, then checks it. The pidfd comes back only for `Alive`.
fn open(pid: i32, start: u64) -> (ProcState, Option<OwnedFd>) {
    if pid <= SYSTEM_PIDS {
        return (ProcState::NotOwned, None);
    }
    let process = match pidfd(pid) {
        Ok(process) => process,
        Err(e) if e.raw_os_error() == Some(libc::ESRCH) => return (ProcState::Gone, None),
        Err(_) => return (ProcState::NotOwned, None),
    };
    // SAFETY: getuid has no preconditions and cannot fail.
    let me = unsafe { libc::getuid() };
    let state = state_rules::linux_state(&facts(&process, pid), start, me);
    (state, (state == ProcState::Alive).then_some(process))
}

fn facts(process: &OwnedFd, pid: i32) -> LinuxFacts {
    // Not `read_to_string`: a program can put any bytes in its name.
    let read = |file: &str| {
        let bytes = std::fs::read(format!("/proc/{pid}/{file}")).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    let stat = read("stat").and_then(|text| processes::stat(&text));
    let uid = read("status").and_then(|text| processes::uid(&text));
    LinuxFacts {
        // Last: if it still runs now, the files above were its own.
        exited: exited(process),
        stat: stat.map(|s| (s.state, s.start)),
        uid,
    }
}

/// Kernel 5.3. `close-on-exec` is always on.
fn pidfd(pid: i32) -> io::Result<OwnedFd> {
    let none: libc::c_long = 0;
    // SAFETY: two numbers and no pointers; the result is checked.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, libc::c_long::from(pid), none) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let fd = RawFd::try_from(fd).map_err(io::Error::other)?;
    // SAFETY: a new descriptor that nothing else owns or closes.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// A pidfd becomes readable when its process has ended, also as a zombie.
fn exited(process: &OwnedFd) -> bool {
    let mut poll = libc::pollfd {
        fd: process.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid entry for the call; zero means no wait.
    let ready = unsafe { libc::poll(&mut poll, 1, 0) };
    ready > 0 && poll.revents & libc::POLLIN != 0
}

/// Kernel 5.1. Never `kill()`: that would follow the pid, not the process.
fn send(process: &OwnedFd, signal: Signal) -> io::Result<()> {
    let number = match signal {
        Signal::Term => libc::SIGTERM,
        Signal::Kill => libc::SIGKILL,
    };
    let no_info = std::ptr::null::<libc::siginfo_t>();
    let flags: libc::c_long = 0;
    // SAFETY: the descriptor is an open pidfd, and a null `siginfo_t` is allowed:
    // the kernel then fills it as for `kill`.
    let sent = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            libc::c_long::from(process.as_raw_fd()),
            libc::c_long::from(number),
            no_info,
            flags,
        )
    };
    if sent == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
