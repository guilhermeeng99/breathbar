//! AC-2: `Critical` counts the live condition for 2 min; re-arm after 10 min.

use super::*;
use crate::notify::Event;
use crate::notify::thresholds::{COOLDOWN_CRITICAL, CRITICAL_REARM, CRITICAL_SUSTAIN};

const SUSTAIN: u64 = CRITICAL_SUSTAIN.as_secs();
const REARM: u64 = CRITICAL_REARM.as_secs();

fn live() -> HealthReport {
    memory(Level::Critical, false)
}

fn criticals(out: &[String]) -> Vec<&String> {
    out.iter().filter(|s| s.ends_with(" critical")).collect()
}

#[test]
fn memory_live_for_119_s_nothing_120_s_fires() {
    let mut s = Script::new();
    assert_eq!(s.run(0, 115, &live()), none());
    assert_eq!(s.at(SUSTAIN - 1, &live()), none());
    let r = s.step(SUSTAIN, &live());
    assert_eq!(summary(&r), one("deliver critical"));
    assert!(matches!(
        &r.outcomes[0],
        Outcome::Deliver(Event::Critical { reason: Some(x) }) if x.kind == ReasonKind::MemoryPressure
    ));
    assert_eq!(s.run(125, 3600, &live()), none());
}

#[test]
fn a_break_restarts_the_streak() {
    let mut s = Script::new();
    assert_eq!(s.run(0, 100, &live()), none());
    assert_eq!(s.at(105, &memory(Level::Strained, false)), none());
    assert_eq!(s.run(110, 110 + SUSTAIN - 5, &live()), none());
    assert_eq!(s.at(110 + SUSTAIN, &live()), one("deliver critical"));
}

#[test]
fn a_30_s_spike_held_by_the_exit_hold_never_fires() {
    let mut s = Script::new();
    assert_eq!(s.run(0, 25, &live()), none());
    // R2 cleared: the level stays Critical for EXIT_HOLD, `clearing` true.
    assert_eq!(s.run(30, 240, &memory(Level::Critical, true)), none());
}

#[test]
fn thermal_critical_for_120_s_fires_with_its_reason() {
    let mut s = Script::new();
    assert_eq!(s.run(0, SUSTAIN - 5, &thermal_critical()), none());
    let r = s.step(SUSTAIN, &thermal_critical());
    assert!(matches!(
        &r.outcomes[0],
        Outcome::Deliver(Event::Critical { reason: Some(x) }) if x.kind == ReasonKind::Hot
    ));
}

#[test]
fn storage_critical_or_memory_strained_never_fire_critical() {
    let mut s = Script::new();
    let out = s.run(0, 3600, &storage(StorageLevel::Critical, 5 * GB));
    assert_eq!(criticals(&out), Vec::<&String>::new());
    assert_eq!(s.run(3605, 7200, &memory(Level::Strained, false)), none());
}

#[test]
fn rearm_needs_600_s_calm_then_cooldown_for_4_hours() {
    let mut s = Script::new();
    s.run(0, SUSTAIN - 5, &live());
    assert_eq!(s.at(SUSTAIN, &live()), one("deliver critical"));
    // Calm for 599 s, then live for 10 min: nothing.
    let calm0 = SUSTAIN + 5;
    s.run(calm0, calm0 + REARM - 4, &ok());
    assert_eq!(s.at(calm0 + REARM - 1, &ok()), none());
    let live0 = calm0 + REARM;
    assert_eq!(s.run(live0, live0 + 600, &live()), none());
    // Calm for 600 s: re-armed; live again → cooldown (wall < 4 h).
    let calm1 = live0 + 605;
    s.run(calm1, calm1 + REARM - 5, &ok());
    assert_eq!(s.at(calm1 + REARM, &ok()), none());
    let live1 = calm1 + REARM + 5;
    s.run(live1, live1 + SUSTAIN - 5, &live());
    assert_eq!(s.at(live1 + SUSTAIN, &live()), one("cooldown critical"));
    // Calm 600 s again, then live after 4 h of wall time: delivered.
    let calm2 = live1 + SUSTAIN + 5;
    s.run(calm2, calm2 + REARM, &ok());
    s.offset = COOLDOWN_CRITICAL;
    let live2 = calm2 + REARM + 5;
    s.run(live2, live2 + SUSTAIN - 5, &live());
    assert_eq!(s.at(live2 + SUSTAIN, &live()), one("deliver critical"));
}

#[test]
fn a_memory_reason_ranked_out_gives_no_reason() {
    let mut r = live();
    r.reasons.clear();
    let mut s = Script::new();
    s.run(0, SUSTAIN - 5, &r);
    let step = s.step(SUSTAIN, &r);
    assert!(matches!(
        &step.outcomes[0],
        Outcome::Deliver(Event::Critical { reason: None })
    ));
}

// --- SPEC-0029 AC-5: fed by the engine ---

/// Swap-outs above the limit for `secs`, at `pressure`; the criticals.
fn swap_outs(pressure: crate::sampler::PressureLevel, secs: u64) -> usize {
    let mut engine = crate::health::tests::Stream::new();
    engine.sample.memory.pressure = pressure;
    let mut s = Script::new();
    let mut fired = 0;
    for t in (0..=secs).step_by(5) {
        engine.sample.memory.swapouts_total += 20_000_000;
        fired += criticals(&s.at(t, engine.at(t))).len();
    }
    fired
}

#[test]
fn swap_outs_notify_only_with_kernel_pressure() {
    use crate::sampler::PressureLevel;
    assert_eq!(swap_outs(PressureLevel::Normal, 1800), 0);
    assert_eq!(swap_outs(PressureLevel::Warn, 1800), 1);
}
