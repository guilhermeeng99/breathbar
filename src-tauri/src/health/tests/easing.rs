//! SPEC-0029 AC-13: "easing" is true from 30 s after the condition of a level
//! ends until the level drops, and never while the cause goes on.

use super::memory_level::{HOLD, WINDOW, mem, memory_lead, swap_on};
use super::*;
use crate::health::thresholds::{
    CPU_BUSY_FOR, CPU_BUSY_PCT, EASING_AFTER, RUNAWAY_FOR, SWAP_GROWTH_BYTES,
    SWAP_GROWTH_MIN_PRESSURE_PCT, SWAP_GROWTH_WINDOW, SWAPOUT_HEAVY_BYTES,
};

const EASE: u64 = EASING_AFTER.as_secs();

fn cpu_easing(r: &HealthReport) -> bool {
    r.leading.cpu.as_ref().expect("a processor reason").easing
}

#[test]
fn ac13_easing_from_30_s_after_the_burst_until_the_level_drops() {
    let mut s = Stream::new();
    s.run(0, 30);
    s.sample.memory.swapouts_total = SWAPOUT_HEAVY_BYTES + 1;
    // The burst leaves the window at `over`: the first quiet sample.
    let over = 35 + WINDOW;
    for t in (35..over + HOLD).step_by(5) {
        let r = s.at(t);
        assert_eq!(memory_lead(r).easing, t >= over + EASE, "t={t}");
        assert_eq!(r.dims.memory.clearing, t >= over, "t={t}");
    }
    assert_eq!(s.at(over + HOLD).leading.memory, None);
}

#[test]
fn ac13_one_lower_cpu_sample_is_not_easing() {
    let busy = CPU_BUSY_FOR.as_secs();
    let mut s = Stream::new();
    s.sample.cpu.total_pct = 95.0;
    s.run(0, busy);
    s.sample.cpu.total_pct = CPU_BUSY_PCT - 1.0;
    s.at(busy + 5);
    s.sample.cpu.total_pct = 95.0;
    for t in (busy + 10..busy + 300).step_by(5) {
        let r = s.at(t);
        assert_eq!(r.dims.cpu.level, Level::Strained, "t={t}");
        assert!(!r.leading.cpu.as_ref().unwrap().easing, "t={t}");
    }
}

/// A wake empties the swap window; steady swap-outs need up to 120 s to show
/// again, and the card must not say that it is getting better meanwhile.
#[test]
fn ac13_swap_outs_that_go_on_after_a_wake_are_not_easing() {
    let mut s = Stream::new();
    swap_on(&mut s, 0, 300, |_, _| {});
    s.sample.epoch += 1;
    swap_on(&mut s, 305, 700, |t, r| {
        assert_eq!(mem(r), Level::Strained, "t={t}");
        assert!(!memory_lead(r).easing, "t={t}");
    });
    // A data gap does the same.
    swap_on(&mut s, 760, 1100, |t, r| {
        assert!(!memory_lead(r).easing, "t={t}")
    });
    // They end: the window is covered, so easing starts 30 s after it empties.
    let over = 1100 + WINDOW;
    let mut first = None;
    for t in (1105..over + HOLD).step_by(5) {
        let r = s.at(t);
        if r.leading.memory.as_ref().is_some_and(|l| l.easing) {
            first.get_or_insert(t);
        }
    }
    let first = first.expect("easing before the level drops");
    assert!((1100 + EASE..=over + EASE).contains(&first), "{first}");
}

#[test]
fn ac13_swap_growth_after_a_wake_is_not_easing() {
    let win = SWAP_GROWTH_WINDOW.as_secs();
    let mut s = Stream::new();
    s.sample.memory.pressure_pct = SWAP_GROWTH_MIN_PRESSURE_PCT;
    s.run(0, win);
    s.sample.memory.swap_used = SWAP_GROWTH_BYTES + 1;
    assert_eq!(
        memory_lead(s.at(win + 5)).reason.kind,
        ReasonKind::SwapGrowth
    );
    s.sample.epoch += 1;
    for t in (win + 10..2 * win).step_by(5) {
        assert!(!memory_lead(s.at(t)).easing, "not covered yet, t={t}");
    }
    // Pressure falls below the rule's minimum: over, whatever the window says.
    s.sample.memory.pressure_pct = SWAP_GROWTH_MIN_PRESSURE_PCT - 1;
    assert!(!memory_lead(&s.run(2 * win, 2 * win + EASE - 5)).easing);
    assert!(memory_lead(s.at(2 * win + EASE)).easing);
}

#[test]
fn ac13_a_runaway_that_goes_on_after_a_wake_is_not_easing() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![app("com.docker.docker", "Docker", 500, GB, 9.0)]);
    s.run_with_snapshots(0, f);
    s.sample.epoch += 1;
    let mut t = f + 5;
    while t < 2 * f {
        let r = s.run_with_snapshots(t, t);
        assert!(!r.leading.cpu.unwrap().easing, "t={t}");
        t += 5;
    }
    // Quit: easing 30 s after the first snapshot without it.
    s.apps = Some(vec![]);
    assert!(
        !s.run_with_snapshots(t, t + EASE - 5)
            .leading
            .cpu
            .unwrap()
            .easing
    );
    assert!(
        s.run_with_snapshots(t + EASE, t + EASE)
            .leading
            .cpu
            .unwrap()
            .easing
    );
}

#[test]
fn ac13_pressure_that_goes_on_is_not_easing() {
    for pressure in [PressureLevel::Warn, PressureLevel::Critical] {
        let mut s = Stream::new();
        s.sample.memory.pressure = pressure;
        for t in (0..600).step_by(5) {
            let lead = s.at(t).leading.memory.as_ref();
            assert!(lead.is_none_or(|l| !l.easing), "t={t}");
        }
        s.sample.memory.pressure = PressureLevel::Normal;
        assert!(!memory_lead(&s.run(600, 600 + EASE - 5)).easing);
        assert!(memory_lead(s.at(600 + EASE)).easing);
    }
}

/// The growth window is not covered yet, but its rule was never active.
#[test]
fn ac13_easing_in_the_first_10_min_at_high_pressure_pct() {
    let mut s = Stream::new();
    s.sample.memory.pressure_pct = SWAP_GROWTH_MIN_PRESSURE_PCT;
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, 60);
    s.sample.memory.pressure = PressureLevel::Normal;
    assert!(memory_lead(&s.run(65, 65 + EASE)).easing);
}

#[test]
fn ac13_swap_growth_that_goes_on_is_not_easing() {
    let win = SWAP_GROWTH_WINDOW.as_secs();
    let mut s = Stream::new();
    s.sample.memory.pressure_pct = SWAP_GROWTH_MIN_PRESSURE_PCT;
    s.run(0, win);
    s.sample.memory.swap_used = SWAP_GROWTH_BYTES + 1;
    // The low point stays in the window for as long as the window is.
    for t in (win + 5..=2 * win).step_by(5) {
        assert!(!memory_lead(s.at(t)).easing, "t={t}");
    }
}

/// Hot, but in front: someone is using it, so the cause of the warning is over.
#[test]
fn ac13_a_runaway_that_comes_to_the_front_is_easing() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![app("com.docker.docker", "Docker", 500, GB, 9.0)]);
    assert!(!cpu_easing(&s.run_with_snapshots(0, f)));
    s.sample.front_pids = vec![500];
    // Seen by the next snapshot, at `f + 30`.
    assert!(!cpu_easing(&s.run_with_snapshots(f + 5, f + 25 + EASE)));
    assert!(cpu_easing(
        &s.run_with_snapshots(f + 30 + EASE, f + 30 + EASE)
    ));
}

#[test]
fn ac13_a_wake_starts_the_30_s_again() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    s.sample.cpu.total_pct = 95.0;
    let busy = CPU_BUSY_FOR.as_secs();
    s.run(0, busy);
    s.sample.memory.pressure = PressureLevel::Normal;
    s.sample.cpu.total_pct = 12.0;
    let r = s.run(busy + 5, busy + 5 + EASE);
    assert!(memory_lead(&r).easing && cpu_easing(&r));
    s.sample.epoch += 1;
    let wake = busy + 10 + EASE;
    for t in (wake..=wake + EASE).step_by(5) {
        let r = s.at(t);
        let both = (memory_lead(r).easing, cpu_easing(r));
        assert_eq!(both, (t == wake + EASE, t == wake + EASE), "t={t}");
    }
}
