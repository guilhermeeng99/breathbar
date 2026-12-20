//! SPEC-0022 AC-2: the schedule.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::*;

fn t(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000 + secs)
}

fn ok(at: u64) -> Option<Attempt> {
    Some(Attempt {
        at: t(at),
        ok: true,
    })
}

fn failed(at: u64) -> Option<Attempt> {
    Some(Attempt {
        at: t(at),
        ok: false,
    })
}

const H: u64 = 3600;

#[test]
fn startup_delay_counts_from_the_thread_start() {
    assert_eq!(due_in(t(0), None, true), Some(STARTUP_DELAY));
    assert_eq!(STARTUP_DELAY, Duration::from_secs(60));
    assert_eq!(remaining(t(0), t(0), None, true), Some(STARTUP_DELAY));
    assert_eq!(
        remaining(t(45), t(0), None, true),
        Some(Duration::from_secs(15))
    );
    assert_eq!(remaining(t(60), t(0), None, true), Some(Duration::ZERO));
    assert_eq!(remaining(t(600), t(0), None, true), Some(Duration::ZERO));
}

#[test]
fn a_day_after_success_four_hours_after_failure() {
    assert_eq!(PERIOD, Duration::from_secs(24 * H));
    assert_eq!(RETRY_AFTER_FAILURE, Duration::from_secs(4 * H));
    assert_eq!(due_in(t(0), ok(0), true), Some(PERIOD));
    assert_eq!(due_in(t(H), ok(0), true), Some(Duration::from_secs(23 * H)));
    assert_eq!(due_in(t(24 * H), ok(0), true), Some(Duration::ZERO));
    assert_eq!(due_in(t(30 * H), ok(0), true), Some(Duration::ZERO));
    assert_eq!(
        due_in(t(H), failed(0), true),
        Some(Duration::from_secs(3 * H))
    );
    assert_eq!(due_in(t(4 * H), failed(0), true), Some(Duration::ZERO));
    // `remaining` ignores the start once an attempt exists.
    assert_eq!(
        remaining(t(H), t(0), ok(0), true),
        Some(Duration::from_secs(23 * H))
    );
}

#[test]
fn auto_off_is_never_due() {
    assert_eq!(due_in(t(0), None, false), None);
    assert_eq!(due_in(t(99 * H), ok(0), false), None);
    assert_eq!(remaining(t(99 * H), t(0), failed(0), false), None);
    assert!(!panel_should_check(t(99 * H), None, false));
    assert!(!panel_should_check(t(99 * H), failed(0), false));
}

#[test]
fn a_clock_that_went_back_is_due() {
    let later = Some(Attempt {
        at: t(10 * H),
        ok: true,
    });
    assert_eq!(due_in(t(0), later, true), Some(Duration::ZERO));
    assert!(panel_should_check(t(0), later, true));
    // Before the first attempt: the start is in the future, so it is due now.
    assert_eq!(remaining(t(0), t(H), None, true), Some(Duration::ZERO));
}

#[test]
fn the_wait_is_capped_at_an_hour() {
    assert_eq!(MAX_WAIT, Duration::from_secs(H));
    assert_eq!(wait(PERIOD), MAX_WAIT);
    assert_eq!(wait(Duration::from_secs(H + 1)), MAX_WAIT);
    assert_eq!(wait(Duration::from_secs(59)), Duration::from_secs(59));
    assert_eq!(wait(Duration::ZERO), Duration::ZERO);
}

#[test]
fn panel_rule_on_boundaries() {
    assert_eq!(PANEL_MIN_GAP, Duration::from_secs(15 * 60));
    // No attempt yet: check.
    assert!(panel_should_check(t(0), None, true));
    // A success less than a day ago: fresh, no check.
    assert!(!panel_should_check(t(24 * H - 1), ok(0), true));
    // Exactly a day: stale (and far past the gap).
    assert!(panel_should_check(t(24 * H), ok(0), true));
    // A failure: stale, but only once the 15 min gap has passed.
    assert!(!panel_should_check(t(0), failed(0), true));
    assert!(!panel_should_check(t(15 * 60 - 1), failed(0), true));
    assert!(panel_should_check(t(15 * 60), failed(0), true));
}

#[test]
fn offline_panel_opens_check_at_most_four_times_an_hour() {
    let mut last = failed(0);
    let mut checks = 0;
    for minute in 1..=60 {
        let now = t(minute * 60);
        if panel_should_check(now, last, true) {
            checks += 1;
            last = Some(Attempt { at: now, ok: false });
        }
    }
    assert_eq!(checks, 4);
}
