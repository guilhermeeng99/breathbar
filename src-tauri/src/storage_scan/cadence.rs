//! When to scan (SPEC-0018 §3.8), pure: daily, after a launch delay, deferred
//! by heat always and by Low Power Mode up to 72 h; requests ignore both.

use std::time::Duration;

pub const LAUNCH_DELAY: Duration = Duration::from_secs(120);
pub const TICK: Duration = Duration::from_secs(3600);
const DAY: u64 = 24 * 3600;
const OVERDUE: u64 = 72 * 3600;
const CLOCK_BACK: u64 = 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Daily,
    OnDemand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Scan(Trigger),
    Wait(Duration),
}

/// The planner with the default launch delay (the loop uses `_with`).
#[cfg_attr(not(test), allow(dead_code))]
pub fn next_action(
    now_unix: u64,
    since_launch: Duration,
    last: Option<u64>,
    rescan: bool,
    low_power: bool,
    hot: bool,
) -> Action {
    next_action_with(
        LAUNCH_DELAY,
        now_unix,
        since_launch,
        last,
        rescan,
        low_power,
        hot,
    )
}

/// The planner with an explicit launch delay (debug `BREATHBAR_SCAN_DELAY_SECS`).
pub fn next_action_with(
    launch_delay: Duration,
    now_unix: u64,
    since_launch: Duration,
    last: Option<u64>,
    rescan: bool,
    low_power: bool,
    hot: bool,
) -> Action {
    if rescan {
        return Action::Scan(Trigger::OnDemand);
    }
    if since_launch < launch_delay {
        return Action::Wait((launch_delay - since_launch).min(TICK));
    }
    let (due, overdue, until_due) = match last {
        None => (true, true, 0),
        Some(last) if now_unix < last.saturating_sub(CLOCK_BACK) => (true, true, 0),
        Some(last) => {
            let age = now_unix.saturating_sub(last);
            (age >= DAY, age >= OVERDUE, DAY.saturating_sub(age))
        }
    };
    if !due {
        return Action::Wait(Duration::from_secs(until_due).min(TICK));
    }
    if hot || (low_power && !overdue) {
        return Action::Wait(TICK);
    }
    Action::Scan(Trigger::Daily)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_797_760_800;
    const LATE: Duration = Duration::from_secs(600);

    fn plan(last: Option<u64>, low: bool, hot: bool) -> Action {
        next_action(NOW, LATE, last, false, low, hot)
    }

    #[test]
    fn launch_delay() {
        assert_eq!(
            next_action(NOW, Duration::from_secs(20), None, false, false, false),
            Action::Wait(Duration::from_secs(100))
        );
        assert_eq!(
            next_action(NOW, LAUNCH_DELAY, None, false, false, false),
            Action::Scan(Trigger::Daily)
        );
        assert_eq!(
            next_action_with(
                Duration::ZERO,
                NOW,
                Duration::ZERO,
                None,
                false,
                false,
                false
            ),
            Action::Scan(Trigger::Daily)
        );
    }

    #[test]
    fn no_last_is_due() {
        assert_eq!(plan(None, false, false), Action::Scan(Trigger::Daily));
    }

    #[test]
    fn day_boundary() {
        assert_eq!(
            plan(Some(NOW - DAY + 1), false, false),
            Action::Wait(Duration::from_secs(1))
        );
        assert_eq!(
            plan(Some(NOW - DAY), false, false),
            Action::Scan(Trigger::Daily)
        );
        assert_eq!(
            plan(Some(NOW - DAY - 1), false, false),
            Action::Scan(Trigger::Daily)
        );
    }

    #[test]
    fn clock_set_back() {
        assert_eq!(
            plan(Some(NOW + 3601), false, false),
            Action::Scan(Trigger::Daily)
        );
        // Set back, so overdue: Low Power does not defer it.
        assert_eq!(
            plan(Some(NOW + 3601), true, false),
            Action::Scan(Trigger::Daily)
        );
        // Within an hour: just not due yet.
        assert_eq!(plan(Some(NOW + 3600), false, false), Action::Wait(TICK));
    }

    #[test]
    fn low_power_defers_below_72_hours() {
        assert_eq!(plan(Some(NOW - DAY), true, false), Action::Wait(TICK));
        assert_eq!(
            plan(Some(NOW - OVERDUE + 1), true, false),
            Action::Wait(TICK)
        );
        assert_eq!(
            plan(Some(NOW - OVERDUE), true, false),
            Action::Scan(Trigger::Daily)
        );
        assert_eq!(plan(None, true, false), Action::Scan(Trigger::Daily));
    }

    #[test]
    fn heat_always_defers() {
        // `hot` is Serious or Critical (the worker's `matches!`); Fair is not hot.
        assert_eq!(plan(Some(NOW - 10 * DAY), false, true), Action::Wait(TICK));
        assert_eq!(plan(None, true, true), Action::Wait(TICK));
        assert_eq!(
            plan(Some(NOW - DAY), false, false),
            Action::Scan(Trigger::Daily)
        );
    }

    #[test]
    fn on_demand_ignores_power_heat_and_delay() {
        assert_eq!(
            next_action(NOW, Duration::ZERO, Some(NOW), true, true, true),
            Action::Scan(Trigger::OnDemand)
        );
    }

    #[test]
    fn wait_never_exceeds_an_hour() {
        for last in [NOW, NOW - 60, NOW - 3 * 3600] {
            match plan(Some(last), false, false) {
                Action::Wait(d) => assert!(d <= TICK, "{d:?}"),
                a => panic!("{a:?}"),
            }
        }
        match next_action_with(
            Duration::from_secs(9000),
            NOW,
            Duration::ZERO,
            None,
            false,
            false,
            false,
        ) {
            Action::Wait(d) => assert!(d <= TICK),
            a => panic!("{a:?}"),
        }
    }
}
