//! AC-12: the scheduler rules of SPEC-0004 §3.6, with synthetic instants.

use super::*;

fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

fn ms(m: u64) -> Duration {
    Duration::from_millis(m)
}

/// A started scheduler whose first tick (all four jobs) already ran.
fn started() -> (Scheduler, Instant) {
    let t0 = Instant::now();
    let mut s = Scheduler::new(t0);
    s.handle(Event::Start, t0);
    let first = s.deadline();
    s.handle(Event::Due, first);
    (s, first)
}

/// Wakes the scheduler at each deadline until `end`; returns (time, jobs).
/// Asserts every wake runs `Fast` (no wake-up between fast ticks).
fn run_until(s: &mut Scheduler, end: Instant) -> Vec<(Instant, JobSet)> {
    let mut out = Vec::new();
    while s.deadline() < end {
        let t = s.deadline();
        let plan = s.handle(Event::Due, t);
        assert!(
            plan.run.contains(Job::Fast),
            "wake without Fast at {t:?}: {plan:?}"
        );
        out.push((t, plan.run));
    }
    out
}

fn intervals(wakes: &[(Instant, JobSet)], job: Job) -> Vec<Duration> {
    let times: Vec<Instant> = wakes
        .iter()
        .filter(|(_, r)| r.contains(job))
        .map(|(t, _)| *t)
        .collect();
    times.windows(2).map(|w| w[1] - w[0]).collect()
}

fn all_equal(v: &[Duration], d: Duration) -> bool {
    !v.is_empty() && v.iter().all(|&x| x == d)
}

#[test]
fn rule1_start_runs_nothing_then_all_four_after_one_second() {
    let t0 = Instant::now();
    let mut s = Scheduler::new(t0);
    let plan = s.handle(Event::Start, t0);
    assert!(plan.rebaseline);
    assert!(plan.run.is_empty());
    assert_eq!(s.deadline(), t0 + secs(1));
    let plan = s.handle(Event::Due, t0 + secs(1));
    assert_eq!(
        plan.run.iter().collect::<Vec<_>>(),
        vec![Job::Fast, Job::DiskFree, Job::DiskAvailable, Job::Processes]
    );
    assert_eq!(
        plan.run.to_string(),
        "[Fast,DiskFree,DiskAvailable,Processes]"
    );
}

#[test]
fn closed_cadence() {
    let (mut s, t) = started();
    let wakes = run_until(&mut s, t + secs(901));
    assert!(all_equal(&intervals(&wakes, Job::Fast), secs(5)));
    assert!(all_equal(&intervals(&wakes, Job::DiskFree), secs(60)));
    assert!(all_equal(&intervals(&wakes, Job::DiskAvailable), secs(300)));
    assert!(all_equal(&intervals(&wakes, Job::Processes), secs(30)));
}

#[test]
fn rule4_panel_shown_runs_all_then_open_cadence() {
    let (mut s, t) = started();
    let shown_at = t + ms(2_300);
    let plan = s.handle(Event::PanelShown, shown_at);
    assert_eq!(plan.run, JobSet::of(&Job::ALL));
    assert_eq!(s.deadline(), shown_at + secs(2));
    let wakes = run_until(&mut s, shown_at + secs(120));
    assert!(all_equal(&intervals(&wakes, Job::Fast), secs(2)));
    assert!(all_equal(&intervals(&wakes, Job::DiskFree), secs(10)));
    assert!(all_equal(&intervals(&wakes, Job::Processes), secs(2)));
    assert!(!wakes.iter().any(|(_, r)| r.contains(Job::DiskAvailable)));
}

#[test]
fn rule5_panel_hidden_restores_closed_deadlines_without_running() {
    let (mut s, t) = started();
    s.handle(Event::PanelShown, t + secs(1));
    run_until(&mut s, t + secs(20));
    let last_fast = s.last_run[Job::Fast as usize].unwrap();
    let plan = s.handle(Event::PanelHidden, t + ms(20_500));
    assert!(plan.run.is_empty());
    assert_eq!(s.deadline(), last_fast + secs(5));
    let wakes = run_until(&mut s, t + secs(400));
    assert!(all_equal(&intervals(&wakes, Job::Fast), secs(5)));
    // Every slow job is back on the 5 s grid with its closed period.
    assert!(all_equal(&intervals(&wakes, Job::Processes), secs(30)));
    assert!(all_equal(&intervals(&wakes, Job::DiskFree), secs(60)));
}

#[test]
fn hidden_long_after_last_fast_runs_now() {
    let (mut s, t) = started();
    s.handle(Event::PanelShown, t);
    let plan = s.handle(Event::PanelHidden, t + secs(30));
    assert!(plan.run.is_empty());
    assert_eq!(s.deadline(), t + secs(30));
}

#[test]
fn alignment_over_ten_minutes_with_transitions() {
    let (mut s, t) = started();
    // run_until asserts every wake carries Fast.
    let mut wakes = run_until(&mut s, t + secs(60));
    s.handle(Event::PanelShown, t + ms(61_700));
    wakes.extend(run_until(&mut s, t + secs(75)));
    s.handle(Event::PanelHidden, t + ms(75_300));
    wakes = run_until(&mut s, t + secs(150));
    s.handle(Event::WillSleep, t + ms(150_100));
    s.handle(Event::DidWake, t + ms(150_900));
    let after_wake = run_until(&mut s, t + secs(200));
    s.set_elevated(true);
    let elevated = run_until(&mut s, t + secs(260));
    s.set_elevated(false);
    let back = run_until(&mut s, t + secs(600));
    for w in [&wakes, &after_wake, &elevated, &back] {
        assert!(all_equal(&intervals(w, Job::Fast), secs(5)), "{w:?}");
    }
}

#[test]
fn rule3_no_catch_up_after_late_wake() {
    let (mut s, _) = started();
    let d = s.deadline();
    let plan = s.handle(Event::Due, d + secs(40));
    assert!(plan.run.contains(Job::Fast));
    assert_eq!(s.deadline(), d + secs(45));
    let plan = s.handle(Event::Due, d + secs(45));
    assert!(plan.run.contains(Job::Fast));
    assert_eq!(s.deadline(), d + secs(50));
}

#[test]
fn rule2_jobs_within_250ms_run_together() {
    let (mut s, _) = started();
    let fast = s.deadline();
    s.next[Job::DiskFree as usize] = fast + ms(200);
    assert!(s.handle(Event::Due, fast).run.contains(Job::DiskFree));
    let fast = s.deadline();
    s.next[Job::DiskFree as usize] = fast + ms(300);
    assert!(!s.handle(Event::Due, fast).run.contains(Job::DiskFree));
}

#[test]
fn rule6_sleep_pauses() {
    let (mut s, t) = started();
    assert!(s.handle(Event::WillSleep, t + secs(2)).run.is_empty());
    assert_eq!(s.deadline(), t + secs(2) + PAUSE_SAFETY_NET);
    assert_eq!(s.handle(Event::Due, t + secs(60)), Plan::default());
    assert!(s.handle(Event::SystemChanged, t + secs(61)).run.is_empty());
}

#[test]
fn rule7_wake_rebaselines_and_runs_fast_and_disks_after_one_second() {
    let (mut s, t) = started();
    s.handle(Event::WillSleep, t + secs(2));
    let woke = t + secs(3);
    let plan = s.handle(Event::DidWake, woke);
    assert!(plan.rebaseline && plan.run.is_empty() && !plan.safety_net);
    assert_eq!(s.deadline(), woke + secs(1));
    let run = s.handle(Event::Due, woke + secs(1)).run;
    for job in [Job::Fast, Job::DiskFree, Job::DiskAvailable] {
        assert!(run.contains(job), "{run:?}");
    }
}

#[test]
fn rule8_system_changed_trailing_edge() {
    let (mut s, t) = started();
    let grid = s.deadline();
    let first = t + ms(1_100);
    assert_eq!(
        s.handle(Event::SystemChanged, first).run,
        JobSet::of(&[Job::Fast])
    );
    assert!(
        s.handle(Event::SystemChanged, first + ms(500))
            .run
            .is_empty()
    );
    assert_eq!(s.deadline(), first + secs(1));
    assert!(
        s.handle(Event::SystemChanged, first + ms(800))
            .run
            .is_empty()
    );
    assert_eq!(s.deadline(), first + secs(1), "a third adds nothing");
    let plan = s.handle(Event::Due, first + secs(1));
    assert_eq!(plan.run, JobSet::of(&[Job::Fast]));
    assert_eq!(s.deadline(), grid, "the fast grid did not move");
}

#[test]
fn rule9_elevated_moves_processes_to_5s_and_back() {
    let (mut s, t) = started();
    run_until(&mut s, t + secs(31));
    s.set_elevated(true);
    let wakes = run_until(&mut s, t + secs(91));
    assert!(all_equal(&intervals(&wakes, Job::Processes), secs(5)));
    s.set_elevated(false);
    let wakes = run_until(&mut s, t + secs(300));
    assert!(all_equal(&intervals(&wakes, Job::Processes), secs(30)));
}

#[test]
fn rule9_elevated_has_no_effect_while_open() {
    let (mut s, t) = started();
    s.handle(Event::PanelShown, t);
    s.set_elevated(true);
    let wakes = run_until(&mut s, t + secs(30));
    assert!(all_equal(&intervals(&wakes, Job::Processes), secs(2)));
}

#[test]
fn rule10_paused_safety_net() {
    let (mut s, t) = started();
    s.handle(Event::WillSleep, t);
    assert_eq!(s.handle(Event::Due, t + secs(29 * 60)), Plan::default());
    let at = t + PAUSE_SAFETY_NET;
    let plan = s.handle(Event::Due, at);
    assert!(plan.rebaseline && plan.safety_net && plan.run.is_empty());
    assert_eq!(s.deadline(), at + secs(1));
    assert!(s.handle(Event::Due, at + secs(1)).run.contains(Job::Fast));
}

/// Maintenance work with the lid closed also counts as awake time.
#[test]
fn rule10_dark_wake_waits_again() {
    let (mut s, t) = started();
    s.handle(Event::WillSleep, t);
    let at = t + PAUSE_SAFETY_NET;
    assert_eq!(s.handle(Event::DarkWake, at), Plan::default());
    assert!(s.paused());
    assert_eq!(s.deadline(), at + PAUSE_SAFETY_NET);
    // The display is on at the next check: the net works as before.
    assert!(s.handle(Event::Due, at + PAUSE_SAFETY_NET).safety_net);
    // Not paused: nothing to put off.
    let next = s.deadline();
    assert_eq!(s.handle(Event::DarkWake, next), Plan::default());
    assert!(!s.paused());
    assert_eq!(s.deadline(), next);
}

#[test]
fn did_wake_while_running_is_harmless() {
    let (mut s, t) = started();
    let plan = s.handle(Event::DidWake, t + secs(2));
    assert!(plan.rebaseline);
    assert_eq!(s.deadline(), t + secs(3));
}

#[test]
fn late_wake_not_a_multiple_of_the_period_keeps_slow_jobs_on_the_grid() {
    for open in [false, true] {
        let (mut s, t) = started();
        if open {
            s.handle(Event::PanelShown, t + ms(100));
        }
        let d = s.deadline();
        // A wake 7.3 s late moves the fast grid off its old phase.
        let plan = s.handle(Event::Due, d + ms(7_300));
        assert!(plan.run.contains(Job::Fast));
        // run_until asserts every later wake contains Fast.
        let wakes = run_until(&mut s, d + secs(400));
        assert!(!wakes.is_empty(), "open={open}");
    }
}

#[test]
fn rule8_event_after_a_stale_trailing_deadline_runs_fast_once() {
    let (mut s, t) = started();
    let first = t + ms(1_100);
    s.handle(Event::SystemChanged, first);
    s.handle(Event::SystemChanged, first + ms(500)); // sets extra = first + 1 s
    // Arrives after the trailing deadline passed but before its Due was handled.
    let plan = s.handle(Event::SystemChanged, first + ms(1_050));
    assert_eq!(plan.run, JobSet::of(&[Job::Fast]));
    let next = s.deadline();
    assert!(
        next > first + ms(1_050),
        "stale trailing deadline left behind: {next:?}"
    );
}
