//! The OS side of a quit on Windows (SPEC-0032 §3.9). The only file that may
//! end a process there. The types and traits are in `os_types`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use tauri::AppHandle;
use windows::Win32::Foundation::{
    ERROR_INVALID_PARAMETER, FILETIME, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Threading::{
    GetProcessId, GetProcessTimes, IsProcessCritical, OpenProcess, PROCESS_ACCESS_RIGHTS,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
    WaitForSingleObject,
};
use windows::core::BOOL;

use super::deny_windows::SYSTEM_PIDS;
#[cfg(test)]
pub use super::os_types::run_gated;
pub use super::os_types::{
    GuiJob, GuiOutcome, KillResult, MainThreadTimeout, ProcOs, ProcState, QuitOs, Signal, escalate,
};
use super::state_rules::{self, WindowsFacts};
use crate::{processes, top_windows};

const READ: PROCESS_ACCESS_RIGHTS =
    PROCESS_ACCESS_RIGHTS(PROCESS_QUERY_LIMITED_INFORMATION.0 | PROCESS_SYNCHRONIZE.0);
const READ_AND_END: PROCESS_ACCESS_RIGHTS = PROCESS_ACCESS_RIGHTS(READ.0 | PROCESS_TERMINATE.0);

/// Reads the state of a process, for quits in progress. Never ends one.
#[derive(Clone, Copy, Debug, Default)]
pub struct SysProcs;

impl ProcOs for SysProcs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        open(pid, start_secs, READ).0
    }

    fn kill(&self, _pid: i32, _signal: Signal) -> KillResult {
        KillResult::NotOwned
    }
}

/// The processes that one request opened and may end. An open handle keeps the
/// pid from being given to another process, so what `state` checked is what
/// `kill` ends.
#[derive(Default)]
pub struct Opened(RefCell<HashMap<i32, OwnedHandle>>);

impl ProcOs for Opened {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        let (state, handle) = open(pid, start_secs, READ_AND_END);
        // The last answer counts: after a "no" there is nothing to end.
        let mut opened = self.0.borrow_mut();
        match handle {
            Some(handle) => opened.insert(pid, handle),
            None => opened.remove(&pid),
        };
        state
    }

    /// Windows has one way to end a process, for `Term` and `Kill` alike.
    fn kill(&self, pid: i32, _signal: Signal) -> KillResult {
        let opened = self.0.borrow();
        let Some(process) = opened.get(&pid) else {
            return KillResult::NotOwned;
        };
        // SAFETY: the handle is open, with the right to end this process.
        match unsafe { TerminateProcess(raw(process), 1) } {
            Ok(()) => KillResult::Delivered,
            // The call also fails for a process that has just ended.
            Err(_) if exited(process) == Some(true) => KillResult::Gone,
            Err(e) => {
                log::warn!("quit: Windows did not end a process: {e}");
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

/// `WM_CLOSE` to each window of `job.pids`, listed now. A force asks nobody:
/// every target is ended directly.
pub fn ask_windows(job: &GuiJob) -> Result<GuiOutcome, MainThreadTimeout> {
    if job.force {
        return Ok(GuiOutcome::default());
    }
    // "I cannot see the windows" must not become "it has none, so end it".
    let windows = top_windows::try_list().ok_or_else(|| {
        log::warn!("quit: Windows did not list its windows");
        MainThreadTimeout
    })?;
    let theirs = windows.iter().filter(|w| job.pids.contains(&w.pid));
    Ok(state_rules::outcome(
        theirs.map(|w| (w.pid, top_windows::ask_to_close(w))),
    ))
}

/// Opens the process, then checks it. The handle comes back only for `Alive`.
fn open(pid: i32, start: u64, rights: PROCESS_ACCESS_RIGHTS) -> (ProcState, Option<OwnedHandle>) {
    let id = match u32::try_from(pid) {
        Ok(id) if pid > SYSTEM_PIDS => id,
        _ => return (ProcState::NotOwned, None),
    };
    // SAFETY: takes no pointers; the result is checked.
    let process = match unsafe { OpenProcess(rights, false, id) } {
        // SAFETY: a new handle that nothing else owns or closes.
        Ok(handle) => unsafe { OwnedHandle::from_raw_handle(handle.0) },
        // No process has this pid.
        Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => {
            return (ProcState::Gone, None);
        }
        Err(_) => return (ProcState::NotOwned, None),
    };
    // Windows ignores the last two bits of a pid that it is asked to open.
    // SAFETY: the handle is open, with the right to query.
    if unsafe { GetProcessId(raw(&process)) } != id {
        return (ProcState::Gone, None);
    }
    let state = state_rules::windows_state(&facts(&process, pid), start);
    (state, (state == ProcState::Alive).then_some(process))
}

fn facts(process: &OwnedHandle, pid: i32) -> WindowsFacts {
    let mut critical = BOOL::default();
    // SAFETY: the handle has the right to query, and the flag is valid for the call.
    let asked = unsafe { IsProcessCritical(raw(process), &mut critical) };
    WindowsFacts {
        start: started(process),
        // Cannot say = has not ended: then the other facts decide.
        exited: exited(process) == Some(true),
        critical: asked.is_ok().then(|| critical.as_bool()),
        // Asks by pid, which is this process as long as the handle is open.
        ours: processes::ours(pid),
    }
}

/// `CreateTime`, in 100 ns units, as the process list has it.
fn started(process: &OwnedHandle) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [created, exit, kernel, user] = &mut times;
    // SAFETY: the handle has the right to query, and the four are valid for the call.
    unsafe { GetProcessTimes(raw(process), created, exit, kernel, user) }.ok()?;
    Some(u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
}

/// The handle of a process is signalled when it has ended. `None`: cannot say.
fn exited(process: &OwnedHandle) -> Option<bool> {
    // SAFETY: the handle has the right to synchronize; zero means no wait.
    match unsafe { WaitForSingleObject(raw(process), 0) } {
        WAIT_OBJECT_0 => Some(true),
        WAIT_TIMEOUT => Some(false),
        _ => None,
    }
}

fn raw(process: &OwnedHandle) -> HANDLE {
    HANDLE(process.as_raw_handle())
}
