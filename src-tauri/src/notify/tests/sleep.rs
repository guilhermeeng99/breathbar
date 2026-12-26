//! SPEC-0035 AC-4: after a sleep the streaks start again; what is armed and
//! the ledger stay.

use super::*;
use crate::notify::thresholds::{CRITICAL_REARM, CRITICAL_SUSTAIN};

const SUSTAIN: u64 = CRITICAL_SUSTAIN.as_secs();
const REARM: u64 = CRITICAL_REARM.as_secs();

fn live() -> HealthReport {
    memory(Level::Critical, false)
}

#[test]
fn a_critical_state_from_before_needs_the_whole_time_again() {
    let mut s = Script::new();
    assert_eq!(s.run(0, SUSTAIN - 5, &live()), none());
    s.policy.restart_streaks();
    // An hour of sleep that the clock counted.
    let woke = 3600;
    assert_eq!(s.run(woke, woke + SUSTAIN - 5, &live()), none());
    assert_eq!(s.at(woke + SUSTAIN, &live()), one("deliver critical"));
}

#[test]
fn a_sleep_re_arms_nothing_and_keeps_the_ledger() {
    let mut s = Script::new();
    s.run(0, SUSTAIN, &live());
    let sent = s.policy.ledger().clone();
    assert_eq!(s.at(SUSTAIN + 5, &ok()), none());
    s.policy.restart_streaks();
    assert_eq!(s.policy.ledger(), &sent);
    // The calm time from before the sleep does not count: still not armed.
    let woke = SUSTAIN + 5 + REARM;
    assert_eq!(s.at(woke, &ok()), none());
    s.offset = 24 * H;
    assert_eq!(s.run(woke + 5, woke + 5 + SUSTAIN * 2, &live()), none());
}
