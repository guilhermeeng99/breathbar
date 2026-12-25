//! SPEC-0029: swap-outs alone are Strained, Critical needs the kernel too
//! (AC-1 to AC-4), each card's leading reason (AC-6), the logged values (AC-9)
//! and "easing" (AC-13).

use super::*;
use crate::health::engine::memory_values;
use crate::health::thresholds::{
    CPU_BUSY_FOR, CPU_BUSY_PCT, EASING_AFTER, EXIT_HOLD, MEM_CRITICAL_FOR, RUNAWAY_FOR,
    SWAP_GROWTH_BYTES, SWAP_GROWTH_MIN_PRESSURE_PCT, SWAP_GROWTH_WINDOW, SWAPOUT_CRITICAL_WARN_FOR,
    SWAPOUT_HEAVY_BYTES, SWAPOUT_WINDOW,
};
use crate::health::{Dimension, Lead};

const HOLD: u64 = EXIT_HOLD.as_secs();
const EASE: u64 = EASING_AFTER.as_secs();
const WINDOW: u64 = SWAPOUT_WINDOW.as_secs();
/// 240 MB in 120 s: above the limit for as long as it goes on.
const STEADY_PER_STEP: u64 = 10_000_000;

fn mem(r: &HealthReport) -> Level {
    r.dims.memory.level
}

fn memory_lead(r: &HealthReport) -> &Lead {
    r.leading.memory.as_ref().expect("a memory reason")
}

fn swapping(r: &HealthReport) -> Vec<Severity> {
    r.reasons
        .iter()
        .filter(|x| x.kind == ReasonKind::Swapping)
        .map(|x| x.severity)
        .collect()
}

/// Steps every 5 s with steady swap-outs; `each` sees every report.
fn swap_on(s: &mut Stream, from: u64, to: u64, mut each: impl FnMut(u64, &HealthReport)) {
    for t in (from..=to).step_by(5) {
        s.sample.memory.swapouts_total += STEADY_PER_STEP;
        each(t, s.at(t));
    }
}

// --- AC-1 to AC-4 ---

#[test]
fn ac1_swap_outs_alone_are_strained() {
    let burst = |bytes: u64| {
        let mut s = Stream::new();
        s.run(0, 30);
        s.sample.memory.swapouts_total = bytes;
        // Long enough for any "held for" to pass.
        s.run(35, 35 + WINDOW - 5)
    };
    let r = burst(SWAPOUT_HEAVY_BYTES + 1);
    assert_eq!(mem(&r), Level::Strained);
    assert_eq!(swapping(&r), [Severity::Strained]);
    assert_eq!(memory_lead(&r).reason.kind, ReasonKind::Swapping);
    assert_eq!(mem(&burst(SWAPOUT_HEAVY_BYTES)), Level::Ok);
}

#[test]
fn ac2_swap_outs_with_pressure_become_critical_after_30_s() {
    let mut s = Stream::new();
    s.run(0, 30);
    s.sample.memory.swapouts_total = SWAPOUT_HEAVY_BYTES + 1;
    s.sample.memory.pressure = PressureLevel::Warn;
    let warned = 35 + SWAPOUT_CRITICAL_WARN_FOR.as_secs();
    let r = s.run(35, warned - 5);
    assert_eq!(
        (mem(&r), swapping(&r)),
        (Level::Strained, vec![Severity::Strained])
    );
    let r = s.at(warned).clone();
    assert_eq!(
        (mem(&r), swapping(&r)),
        (Level::Critical, vec![Severity::Critical])
    );
    // The reason starts with the rule that gives its severity.
    assert_eq!(memory_lead(&r).reason.since_wall, WALL0 + warned);
    // One sample of Warn during a burst is not enough.
    let mut s = Stream::new();
    s.run(0, 30);
    s.sample.memory.swapouts_total = SWAPOUT_HEAVY_BYTES + 1;
    s.sample.memory.pressure = PressureLevel::Warn;
    s.at(35);
    s.sample.memory.pressure = PressureLevel::Normal;
    assert_eq!(mem(&s.run(40, 35 + WINDOW)), Level::Strained);
}

#[test]
fn ac3_critical_steps_down_while_swap_outs_go_on() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    swap_on(&mut s, 0, 200, |_, _| {});
    assert_eq!(mem(s.last.as_ref().unwrap()), Level::Critical);
    s.sample.memory.pressure = PressureLevel::Normal;
    // R1 leaves at the same time as R4c; only R4 is left.
    swap_on(&mut s, 205, 205 + HOLD - 5, |t, r| {
        assert_eq!(mem(r), Level::Critical, "t={t}");
        assert!(r.dims.memory.clearing, "t={t}");
        assert!(!memory_lead(r).easing, "the swap-outs go on, t={t}");
    });
    swap_on(&mut s, 205 + HOLD, 205 + 2 * HOLD, |t, r| {
        assert_eq!(
            (mem(r), swapping(r)),
            (Level::Strained, vec![Severity::Strained]),
            "t={t}"
        );
        assert!(!r.dims.memory.clearing, "t={t}");
    });
}

#[test]
fn ac4_kernel_critical_needs_no_swap_outs() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Critical;
    let r = s.run(0, MEM_CRITICAL_FOR.as_secs());
    assert_eq!((mem(&r), swapping(&r)), (Level::Critical, vec![]));
    assert_eq!(memory_lead(&r).reason.kind, ReasonKind::MemoryPressure);
}

// --- AC-6 ---

#[test]
fn ac6_a_reason_cut_from_the_list_still_leads_its_card() {
    let mut s = Stream::new();
    s.apps = Some(vec![app("com.docker.docker", "Docker", 500, GB, 9.0)]);
    s.sample.memory.pressure = PressureLevel::Critical;
    s.sample.thermal = ThermalState::Critical;
    s.sample.disk = Some(disk(5 * GB, 4 * GB));
    let r = s.run_with_snapshots(0, RUNAWAY_FOR.as_secs() + 30);
    assert!(r.reasons.iter().all(|x| x.dimension != Dimension::Cpu));
    let cpu = r.leading.cpu.as_ref().expect("the processor card's reason");
    assert_eq!(cpu.reason.culprits[0].name, "Docker");
    assert_eq!(memory_lead(&r).reason.dimension, Dimension::Memory);
}

#[test]
fn ac6_the_app_that_is_still_busy_comes_first() {
    let old = || app("com.a.old", "Old", 501, GB, 9.0);
    let new = || app("com.b.new", "New", 502, GB, 9.0);
    let lead = |r: &HealthReport| {
        r.leading.cpu.as_ref().unwrap().reason.culprits[0]
            .name
            .clone()
    };
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![old()]);
    s.run_with_snapshots(0, 25);
    s.apps = Some(vec![old(), new()]);
    let r = s.run_with_snapshots(30, 30 + f);
    assert_eq!(
        (r.runaways.len(), lead(&r)),
        (2, "Old".to_owned()),
        "older first"
    );
    // "Old" quits: its rule stays for the exit hold, but no longer leads.
    s.apps = Some(vec![new()]);
    let r = s.run_with_snapshots(60 + f, 60 + f + HOLD - 5);
    assert_eq!((r.runaways.len(), lead(&r)), (2, "New".to_owned()));
    assert!(!r.leading.cpu.as_ref().unwrap().easing);
}

#[test]
fn ac6_forced_levels() {
    let mut s = Stream::new();
    s.sample.cpu.total_pct = 100.0;
    let real = s.run(0, CPU_BUSY_FOR.as_secs());
    assert!(real.leading.cpu.is_some());
    for level in [Level::Ok, Level::Strained, Level::Critical] {
        let forced = real.forced(level, None);
        check_leading(&forced);
        assert!(forced.leading.memory.is_none_or(|l| !l.easing));
    }
}

// --- AC-9 ---

#[test]
fn ac9_logged_values() {
    let mut s = ok_sample();
    s.memory.pressure_pct = 38;
    s.memory.swap_used = 2_140_000_000;
    let line = memory_values(&s, 412_700_000);
    assert_eq!(line, "level=1 pct=38 swapout=412MB/120s swap=2.1GB");
    s.memory.pressure = PressureLevel::Critical;
    assert!(memory_values(&s, 0).starts_with("level=4 pct=38 swapout=0MB/"));
}

// --- AC-13 ---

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
