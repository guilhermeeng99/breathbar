//! When to check (SPEC-0022 §3.4). PURE: wall clock in, durations out.
//! Wall clock, not `Instant`, so a night of sleep counts.

use std::time::{Duration, SystemTime};

/// The first check, after the thread starts.
pub const STARTUP_DELAY: Duration = Duration::from_secs(60);
/// Between successful checks.
pub const PERIOD: Duration = Duration::from_secs(24 * 3600);
/// After a failed check (or download).
pub const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(4 * 3600);
/// Panel opens closer than this to the last attempt never check.
pub const PANEL_MIN_GAP: Duration = Duration::from_secs(15 * 60);
/// The thread re-reads the wall clock at least this often.
pub const MAX_WAIT: Duration = Duration::from_secs(3600);

/// One check attempt, in memory only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub at: SystemTime,
    pub ok: bool,
}

/// `at + d - now`, floored at 0. A clock that went back (`now < at`) is due.
fn left(now: SystemTime, at: SystemTime, d: Duration) -> Duration {
    match now.duration_since(at) {
        Ok(elapsed) => d.saturating_sub(elapsed),
        Err(_) => Duration::ZERO,
    }
}

/// Time until the next automatic check: `None` with `auto` off; with no
/// attempt yet, `STARTUP_DELAY` (counted from the thread start by
/// [`remaining`]); else 24 h after a success, 4 h after a failure.
pub fn due_in(now: SystemTime, last: Option<Attempt>, auto: bool) -> Option<Duration> {
    if !auto {
        return None;
    }
    Some(match last {
        None => STARTUP_DELAY,
        Some(a) => left(now, a.at, if a.ok { PERIOD } else { RETRY_AFTER_FAILURE }),
    })
}

/// What the thread waits for: [`due_in`], with the startup delay counted
/// from `started`. The caller caps it at [`MAX_WAIT`] (see [`wait`]).
pub fn remaining(
    now: SystemTime,
    started: SystemTime,
    last: Option<Attempt>,
    auto: bool,
) -> Option<Duration> {
    let due = due_in(now, last, auto)?;
    Some(match last {
        None => left(now, started, due),
        Some(_) => due,
    })
}

/// The `recv_timeout` argument: `min(remaining, MAX_WAIT)`.
pub fn wait(remaining: Duration) -> Duration {
    remaining.min(MAX_WAIT)
}

/// Opening the panel checks when `auto` is on, no attempt succeeded in the
/// last `PERIOD`, and no attempt at all happened in the last `PANEL_MIN_GAP`.
pub fn panel_should_check(now: SystemTime, last: Option<Attempt>, auto: bool) -> bool {
    if !auto {
        return false;
    }
    let Some(a) = last else {
        return true;
    };
    let since = |d: Duration| left(now, a.at, d).is_zero();
    let stale = !a.ok || since(PERIOD);
    stale && since(PANEL_MIN_GAP)
}

#[cfg(test)]
#[path = "schedule_tests.rs"]
mod tests;
