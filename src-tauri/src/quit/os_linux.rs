//! The OS side of a quit on Linux (SPEC-0032 §3.9). The only file that may
//! end a process there. The types and traits are in `os_types`.

use tauri::AppHandle;

#[cfg(test)]
pub use super::os_types::run_gated;
pub use super::os_types::{
    GuiJob, GuiOutcome, KillResult, MainThreadTimeout, ProcOs, ProcState, QuitOs, Signal, escalate,
};

/// Reads the state of a process, for quits in progress. Never ends one.
#[derive(Clone, Copy, Debug, Default)]
pub struct SysProcs;

impl ProcOs for SysProcs {
    // SPEC-0032 fills this. "Not ours" refuses every request until then.
    fn state(&self, _pid: i32, _start_secs: u64) -> ProcState {
        ProcState::NotOwned
    }

    fn kill(&self, _pid: i32, _signal: Signal) -> KillResult {
        KillResult::NotOwned
    }
}

/// What one request does: it acts only on processes that it opened itself.
pub struct AppOs {
    pub app: AppHandle,
}

impl AppOs {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl ProcOs for AppOs {
    // SPEC-0032 fills this: open the process, check it and keep it.
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        SysProcs.state(pid, start_secs)
    }

    // SPEC-0032 fills this: `pidfd_send_signal` on a descriptor that `state` opened.
    fn kill(&self, _pid: i32, _signal: Signal) -> KillResult {
        KillResult::NotOwned
    }
}

impl QuitOs for AppOs {
    // SPEC-0032 fills this: `_NET_CLOSE_WINDOW` to the windows of `x11::list`.
    fn gui(&self, _job: GuiJob) -> Result<GuiOutcome, MainThreadTimeout> {
        Ok(GuiOutcome::default())
    }
}
