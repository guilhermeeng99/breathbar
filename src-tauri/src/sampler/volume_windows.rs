//! The space of the user's volume on Windows (SPEC-0031 §3.6). One read answers
//! both disk jobs.

use super::sysctl::CollectError;

/// Capacity and space available to this user, in bytes.
// SPEC-0031 fills this.
pub fn read() -> Result<(u64, u64), CollectError> {
    Err(CollectError::Parse {
        what: "disk (not measured on this system yet)",
    })
}
