//! PURE: what Breathbar never quits on Windows (SPEC-0032 §3.10).

use std::path::Path;

use super::deny::{DenyContext, DenyReason};

/// Pids up to this one are the idle process and the kernel (`System` is pid 4).
const SYSTEM_PIDS: i32 = 4;

/// `Some(reason)` when the row must never be quit.
// SPEC-0032 fills this: the names and the Windows folder. The two
// rules here are final, and no process of another owner is ever signalled.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn check(
    key: &str,
    _bundle_path: Option<&Path>,
    pids: &[i32],
    ctx: &DenyContext,
) -> Option<DenyReason> {
    if pids.iter().any(|&pid| pid <= SYSTEM_PIDS) {
        return Some(DenyReason::Listed);
    }
    if key == ctx.self_key || pids.contains(&ctx.self_pid) {
        return Some(DenyReason::SelfApp);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::tests::{SELF_KEY, SELF_PID, ctx};
    use super::*;

    #[test]
    fn breathbar_and_the_first_pids() {
        let denied = |key, pids: &[i32]| check(key, None, pids, &ctx());
        for pid in [-1, 0, SYSTEM_PIDS] {
            assert_eq!(denied("exe:x", &[500, pid]), Some(DenyReason::Listed));
        }
        assert_eq!(denied(SELF_KEY, &[500]), Some(DenyReason::SelfApp));
        assert_eq!(denied("exe:x", &[SELF_PID]), Some(DenyReason::SelfApp));
        assert_eq!(denied("exe:x", &[SYSTEM_PIDS + 1]), None);
    }
}
