//! AC-10 and AC-11: dedupe, wake and gaps, exit holds.

use std::time::Duration;

use super::*;
use crate::health::StorageLevel;
use crate::health::rules::{Eval, RuleState};
use crate::health::thresholds::{
    EXIT_HOLD, MAX_SAMPLE_GAP, MAX_SNAPSHOT_GAP, MEM_WARN_FOR, RUNAWAY_FOR, STORAGE_LOW_AVAILABLE,
    STORAGE_LOW_EXIT_AVAILABLE, SWAP_GROWTH_MIN_PRESSURE_PCT, SWAP_GROWTH_WINDOW,
    SWAPOUT_HEAVY_BYTES,
};

const HOLD: u64 = EXIT_HOLD.as_secs();

fn mem(r: &HealthReport) -> Level {
    r.dims.memory.level
}

/// How a test interrupts the windows.
#[derive(Clone, Copy)]
enum Break {
    Epoch,
    Gap,
}

#[test]
fn ac10_republish_moves_no_streak() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, 50);
    s.sample.disk = Some(disk(STORAGE_LOW_AVAILABLE - 1, 20 * GB));
    let r = s.republish(70).clone();
    assert_eq!(
        r.dims.storage.level,
        StorageLevel::Low,
        "disk values change"
    );
    assert_eq!(mem(&r), Level::Ok, "the streak still ends at 50 s");
    assert_eq!(mem(s.at(55)), Level::Ok);
    assert_eq!(mem(s.at(60)), Level::Strained);
}

#[test]
fn ac10_epoch_clears_windows() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, 50);
    s.sample.epoch = 1;
    assert_eq!(mem(&s.run(55, 70)), Level::Ok);
}

/// R1 active at 100; the break happens at the step at 105 (or 111 for a gap).
fn r1_break(how: Break, warn_after: bool) -> (Stream, u64) {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    assert_eq!(mem(&s.run(0, 100)), Level::Strained);
    let wake = match how {
        Break::Epoch => {
            s.sample.epoch += 1;
            105
        }
        Break::Gap => 100 + MAX_SAMPLE_GAP.as_secs() + 1,
    };
    if !warn_after {
        s.sample.memory.pressure = PressureLevel::Normal;
    }
    (s, wake)
}

#[test]
fn ac10_r1_across_a_break() {
    for how in [Break::Epoch, Break::Gap] {
        let (mut s, wake) = r1_break(how, true);
        let mut t = wake;
        while t <= wake + 2 * HOLD {
            assert_eq!(mem(s.at(t)), Level::Strained, "t={t}");
            t += 5;
        }
        let (mut s, wake) = r1_break(how, false);
        assert_eq!(mem(&s.run(wake, wake + HOLD - 5)), Level::Strained);
        assert_eq!(mem(s.at(wake + HOLD)), Level::Ok);
    }
}

/// SwapGrowth active at 600 (2 MB/s at 70%); then the break.
fn r3_stream(how: Break) -> (Stream, u64) {
    let mut s = Stream::new();
    s.sample.memory.pressure_pct = SWAP_GROWTH_MIN_PRESSURE_PCT;
    let win = SWAP_GROWTH_WINDOW.as_secs();
    let mut t = 0;
    while t <= win {
        s.sample.memory.swap_used = t * 2_000_000;
        s.at(t);
        t += 5;
    }
    assert!(has(s.last.as_ref().unwrap(), &ReasonKind::SwapGrowth));
    let wake = match how {
        Break::Epoch => {
            s.sample.epoch += 1;
            win + 5
        }
        Break::Gap => win + MAX_SAMPLE_GAP.as_secs() + 1,
    };
    (s, wake)
}

fn swap_active(s: &Stream) -> bool {
    has(s.last.as_ref().unwrap(), &ReasonKind::SwapGrowth)
}

#[test]
fn ac10_r3_across_a_break() {
    let win = SWAP_GROWTH_WINDOW.as_secs();
    for how in [Break::Epoch, Break::Gap] {
        // Still growing: unknown until covered, then Holds again.
        let (mut s, wake) = r3_stream(how);
        let mut t = wake;
        while t <= wake + win + 30 {
            s.sample.memory.swap_used = t * 2_000_000;
            s.at(t);
            assert!(swap_active(&s), "growing t={t}");
            t += 5;
        }
        // Flat: active until covered, then leaves EXIT_HOLD later.
        let (mut s, wake) = r3_stream(how);
        s.run(wake, wake + win + HOLD - 5);
        assert!(swap_active(&s), "flat, inside the hold after coverage");
        s.at(wake + win + HOLD);
        assert!(!swap_active(&s), "flat, hold done");
        // pressure_pct below 70: clear at once.
        let (mut s, wake) = r3_stream(how);
        s.sample.memory.pressure_pct = SWAP_GROWTH_MIN_PRESSURE_PCT - 1;
        s.run(wake, wake + HOLD - 5);
        assert!(swap_active(&s));
        s.at(wake + HOLD);
        assert!(!swap_active(&s));
    }
}

fn docker(cpu: f32) -> AppUsage {
    app("com.docker.docker", "Docker", 500, GB, cpu)
}

fn runaway_active(s: &Stream) -> bool {
    has(
        s.last.as_ref().unwrap(),
        &ReasonKind::CpuRunaway {
            key: "com.docker.docker".into(),
        },
    )
}

/// Runaway active at 300; snapshots resume at `first` after the break.
fn r6_stream(how: Break) -> (Stream, u64) {
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    s.run_with_snapshots(0, 300);
    assert!(runaway_active(&s));
    let first = match how {
        Break::Epoch => {
            s.sample.epoch += 1;
            s.at(305);
            330
        }
        Break::Gap => {
            s.run(305, 355);
            300 + MAX_SNAPSHOT_GAP.as_secs() + 1
        }
    };
    (s, first)
}

/// Fast steps every 5 s in `from..=to`, plus a snapshot (with a fast step)
/// every 30 s from `first`.
fn run_snaps(s: &mut Stream, first: u64, from: u64, to: u64) {
    for t in from..=to {
        let snap = t >= first && (t - first).is_multiple_of(30);
        if snap {
            s.take_snapshot(t);
        }
        if snap || t % 5 == 0 {
            s.at(t);
        }
    }
}

#[test]
fn ac10_r6_across_a_break() {
    let f = RUNAWAY_FOR.as_secs();
    for how in [Break::Epoch, Break::Gap] {
        // Still hot in the background: stays active, Holds again after f.
        let (mut s, first) = r6_stream(how);
        let from = s.sample.at.duration_since(s.base).as_secs() + 1;
        let mut t = from;
        while t <= first + f + 30 {
            run_snaps(&mut s, first, t, t);
            assert!(runaway_active(&s), "hot t={t}");
            t += 1;
        }
        // Gone, frontmost or cooled at the first snapshot: leaves EXIT_HOLD later.
        for change in 0..3 {
            let (mut s, first) = r6_stream(how);
            match change {
                0 => s.apps = Some(vec![]),
                1 => s.apps = Some(vec![docker(8.0)]),
                _ => s.sample.front_pids = vec![500],
            }
            let from = s.sample.at.duration_since(s.base).as_secs() + 1;
            run_snaps(&mut s, first, from, first + HOLD - 1);
            assert!(runaway_active(&s), "change {change}");
            run_snaps(&mut s, first, first + HOLD, first + HOLD);
            assert!(!runaway_active(&s), "change {change}");
        }
    }
}

/// One quieter snapshot is not the end of a runaway: the exit hold (180 s) is
/// shorter than `RUNAWAY_FOR` (300 s), so 60 s of being hot again cancel it.
#[test]
fn ac11_runaway_survives_short_dips() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    s.run_with_snapshots(0, f);
    assert!(runaway_active(&s));
    let since = s.last.as_ref().unwrap().dims.cpu.since;
    // A dip every 240 s: longer than the hold, shorter than a full streak.
    let mut t = f + 5;
    while t < f + 4 * 240 {
        let dip = (t - f) % 240 < 30;
        s.apps = Some(vec![docker(if dip { 8.0 } else { 9.0 })]);
        s.run_with_snapshots(t, t);
        assert!(runaway_active(&s), "t={t}");
        t += 5;
    }
    let cpu = s.last.as_ref().unwrap().dims.cpu;
    assert_eq!(cpu.since, since, "one episode");
    // Quiet for good: leaves one hold after the first quiet snapshot.
    s.apps = Some(vec![docker(8.0)]);
    let quiet = t.next_multiple_of(30);
    s.run_with_snapshots(t, quiet + HOLD - 5);
    assert!(runaway_active(&s));
    assert!(s.last.as_ref().unwrap().dims.cpu.clearing);
    s.run_with_snapshots(quiet + HOLD, quiet + HOLD);
    assert!(!runaway_active(&s));
}

/// A snapshot every 5 s, as while the CPU is Strained.
fn run_fast_snaps(s: &mut Stream, from: u64, to: u64) {
    for t in (from..=to).step_by(5) {
        s.take_snapshot(t);
        s.at(t);
    }
}

/// Hot again near the end of the hold: a streak below 60 s neither clears nor
/// holds, so the rule does not leave in the middle of it.
#[test]
fn ac11_runaway_waits_for_a_streak_that_has_just_begun() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    run_fast_snaps(&mut s, 0, f);
    s.apps = Some(vec![docker(0.1)]);
    run_fast_snaps(&mut s, f + 5, f + 135);
    s.apps = Some(vec![docker(9.0)]);
    for t in (f + 140..f + 400).step_by(5) {
        run_fast_snaps(&mut s, t, t);
        assert!(runaway_active(&s), "t={t}");
    }
}

/// Isolated spikes do not keep a finished runaway: it leaves at the first quiet
/// snapshot after the hold.
#[test]
fn ac11_runaway_isolated_spikes_do_not_keep_it() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    run_fast_snaps(&mut s, 0, f);
    assert!(runaway_active(&s));
    // Quiet from f + 5, with one hot snapshot every 175 s.
    for t in (f + 5..f + 1000).step_by(5) {
        let spike = (t - f).is_multiple_of(175);
        s.apps = Some(vec![docker(if spike { 9.0 } else { 0.1 })]);
        run_fast_snaps(&mut s, t, t);
        assert_eq!(runaway_active(&s), t < f + 5 + HOLD, "t={t}");
    }
}

/// Being in front ends the episode, even for one snapshot: the rule leaves one
/// hold later and needs a full `RUNAWAY_FOR` in the background to come back,
/// with a new start.
#[test]
fn ac11_runaway_ends_when_the_app_comes_to_the_front() {
    let f = RUNAWAY_FOR.as_secs();
    let front = f + 30;
    // Hot in front, and in front with a quieter snapshot.
    for cpu in [9.0, 0.1] {
        let mut s = Stream::new();
        s.apps = Some(vec![docker(9.0)]);
        run_fast_snaps(&mut s, 0, front - 5);
        let since = s.last.as_ref().unwrap().dims.cpu.since;
        s.apps = Some(vec![docker(cpu)]);
        s.sample.front_pids = vec![500];
        run_fast_snaps(&mut s, front, front);
        // Back in the background, hot again.
        s.sample.front_pids = Vec::new();
        s.apps = Some(vec![docker(9.0)]);
        run_fast_snaps(&mut s, front + 5, front + HOLD - 5);
        assert!(runaway_active(&s), "cpu={cpu}");
        assert!(s.last.as_ref().unwrap().dims.cpu.clearing);
        run_fast_snaps(&mut s, front + HOLD, front + HOLD);
        assert!(!runaway_active(&s), "cpu={cpu}");
        run_fast_snaps(&mut s, front + HOLD + 5, front + f);
        assert!(!runaway_active(&s), "cpu={cpu}");
        run_fast_snaps(&mut s, front + f + 5, front + f + 5);
        assert!(runaway_active(&s), "cpu={cpu}");
        assert!(s.last.as_ref().unwrap().dims.cpu.since > since);
    }
}

#[test]
fn ac10_rule_state_hold_survives_unknown() {
    let s = Stream::new();
    let t = |secs| s.t(secs);
    let wall = |_| 0;
    let hold = Duration::from_secs(HOLD);
    let mut r = RuleState::default();
    r.update(Eval::Holds { cond_start: t(0) }, t(0), wall, hold);
    r.update(Eval::Clear, t(10), wall, hold);
    r.update(Eval::Unknown, t(10 + HOLD), wall, hold);
    assert!(r.is_active(), "unknown neither completes nor resets");
    r.update(Eval::Clear, t(10 + HOLD + 5), wall, hold);
    assert!(!r.is_active(), "completes at the first later Clear");
    let mut r = RuleState::default();
    r.update(Eval::Holds { cond_start: t(0) }, t(0), wall, hold);
    r.update(Eval::Clear, t(10), wall, hold);
    r.update(Eval::Unknown, t(50), wall, hold);
    r.update(Eval::Holds { cond_start: t(60) }, t(60), wall, hold);
    r.update(Eval::Clear, t(10 + HOLD), wall, hold);
    assert!(r.is_active(), "a Holds cancelled the running hold");
}

#[test]
fn ac11_exit_hold() {
    let w = MEM_WARN_FOR.as_secs();
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, w);
    s.sample.memory.pressure = PressureLevel::Normal;
    let t1 = w + 5;
    s.run(t1, t1 + HOLD - 5);
    assert_eq!(mem(s.at(t1 + HOLD - 1)), Level::Strained);
    assert_eq!(mem(s.at(t1 + HOLD)), Level::Ok);
    // A Warn streak re-reaching 60 s inside the hold cancels the exit.
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, w);
    s.sample.memory.pressure = PressureLevel::Normal;
    s.at(w + 5);
    s.sample.memory.pressure = PressureLevel::Warn;
    assert_eq!(mem(&s.run(w + 10, w + 10 + 2 * HOLD)), Level::Strained);
}

#[test]
fn ac11_swapping_leaves_after_the_burst_and_the_hold() {
    let mut s = Stream::new();
    s.run(0, 30);
    s.sample.memory.swapouts_total = SWAPOUT_HEAVY_BYTES + 1;
    assert_eq!(mem(s.at(35)), Level::Strained);
    // The burst leaves the 120 s window at 155: first clear evaluation.
    assert_eq!(mem(&s.run(40, 155 + HOLD - 5)), Level::Strained);
    assert_eq!(mem(s.at(155 + HOLD)), Level::Ok);
}

#[test]
fn ac11_cpu_holds_and_no_hold_for_storage() {
    let mut s = Stream::new();
    s.sample.cpu.total_pct = 100.0;
    assert_eq!(s.run(0, 120).dims.cpu.level, Level::Strained);
    s.sample.cpu.total_pct = 10.0;
    assert_eq!(s.run(125, 125 + HOLD - 5).dims.cpu.level, Level::Strained);
    assert_eq!(s.at(125 + HOLD).dims.cpu.level, Level::Ok);
    // Runaway: gone at the snapshot at 330 → leaves at 510.
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    s.run_with_snapshots(0, 325);
    s.apps = Some(vec![]);
    assert_eq!(
        s.run_with_snapshots(330, 330 + HOLD - 5).dims.cpu.level,
        Level::Strained
    );
    assert_eq!(
        s.run_with_snapshots(330 + HOLD, 330 + HOLD).dims.cpu.level,
        Level::Ok
    );
    // Storage: no time hold.
    let mut s = Stream::new();
    s.sample.disk = Some(disk(STORAGE_LOW_AVAILABLE - 1, 20 * GB));
    assert_eq!(s.at(0).dims.storage.level, StorageLevel::Low);
    s.sample.disk = Some(disk(STORAGE_LOW_EXIT_AVAILABLE, 20 * GB));
    assert_eq!(s.at(5).dims.storage.level, StorageLevel::Ok);
}
