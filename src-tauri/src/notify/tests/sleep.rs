//! SPEC-0035 AC-4: after a sleep the streaks start again; what is armed and
//! the ledger stay.

use super::*;
use crate::notify::thresholds::{
    COOLDOWN_CRITICAL, CRITICAL_REARM, CRITICAL_SUSTAIN, RUNAWAY_REARM,
};

const SUSTAIN: u64 = CRITICAL_SUSTAIN.as_secs();
const REARM: u64 = CRITICAL_REARM.as_secs();
const YES: &str = "exe:/usr/bin/yes";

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

/// The cooldown is wall time and in the ledger, so a sleep changes nothing in it.
#[test]
fn a_sleep_keeps_the_cooldown() {
    let mut s = Script::new();
    assert_eq!(s.run(0, SUSTAIN, &live()), one("deliver critical"));
    let calm = SUSTAIN + 5;
    s.run(calm, calm + REARM, &ok());
    s.policy.restart_streaks();
    // Armed again before the sleep, and still armed after it.
    let woke = calm + REARM + H;
    let early = s.run(woke, woke + SUSTAIN, &live());
    assert_eq!(early, one("cooldown critical"));
    assert!(woke + SUSTAIN < COOLDOWN_CRITICAL);
}

#[test]
fn a_runaway_that_calmed_down_before_the_sleep_needs_its_time_again() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &runaways(&[YES], W0)), one("deliver runaway"));
    assert_eq!(s.at(5, &ok()), none());
    s.policy.restart_streaks();
    let woke = 5 + RUNAWAY_REARM.as_secs();
    assert_eq!(s.at(woke, &ok()), none());
    // A day later, so no cooldown hides a wrong answer.
    s.offset = 24 * H;
    assert_eq!(s.at(woke + 5, &runaways(&[YES], W0)), none());
    // The whole time out of the list arms it.
    let calm = woke + 10;
    s.run(calm, calm + RUNAWAY_REARM.as_secs(), &ok());
    let again = calm + RUNAWAY_REARM.as_secs() + 5;
    assert_eq!(s.at(again, &runaways(&[YES], W0)), one("deliver runaway"));
}
