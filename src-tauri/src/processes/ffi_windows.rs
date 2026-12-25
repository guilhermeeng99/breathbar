//! The Windows calls of the process snapshot (SPEC-0032 §3.3): the list, the
//! owner, path, app id and name of a process, and the documented fallback.

use super::nt_windows::{NtLayout, NtProc};

/// Every process, in one call.
// SPEC-0032 fills this: `NtQuerySystemInformation` and `nt_windows::parse`.
#[allow(dead_code)]
pub fn processes() -> Result<Vec<NtProc>, NtLayout> {
    Err(NtLayout)
}

/// Same session, same user, no system account, and not elevated unless
/// Breathbar is. A failure means no: quit asks this again before it acts.
// SPEC-0032 fills this.
#[allow(dead_code)]
pub fn ours(_pid: i32) -> bool {
    false
}
