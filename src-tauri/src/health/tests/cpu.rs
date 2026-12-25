//! AC-5 and AC-6: CPU busy and runaway apps.

use super::*;
use crate::health::thresholds::{
    CPU_BUSY_FOR, CPU_BUSY_PCT, EXIT_HOLD, MAX_SNAPSHOT_GAP, RUNAWAY_CORE_PCT, RUNAWAY_FOR,
};

#[test]
fn ac5_cpu_busy() {
    let f = CPU_BUSY_FOR.as_secs();
    let mut s = Stream::new();
    s.sample.cpu.total_pct = CPU_BUSY_PCT;
    assert_eq!(s.run(0, f - 5).dims.cpu.level, Level::Ok, "115 s");
    let r = s.at(f).clone();
    assert_eq!(r.dims.cpu.level, Level::Strained);
    assert_eq!(kinds(&r), vec!["CpuBusy"]);
    let mut s = Stream::new();
    s.sample.cpu.total_pct = CPU_BUSY_PCT - 0.1;
    assert_eq!(s.run(0, 2 * f).dims.cpu.level, Level::Ok);
    // Never Critical: 100% for 30 min.
    let mut s = Stream::new();
    s.sample.cpu.total_pct = 100.0;
    assert_eq!(
        levels(&s.run(0, 1800)),
        (Level::Strained, Level::Ok, Level::Strained)
    );
}

/// One-core units: `logical_cpus = 10`, so `cpu_pct` = core % / 10.
fn pct(core: f32) -> f32 {
    core / 10.0
}

fn runaway() -> ReasonKind {
    ReasonKind::CpuRunaway {
        key: "com.docker.docker".into(),
    }
}

fn docker(cpu: f32) -> AppUsage {
    app("com.docker.docker", "Docker", 500, GB, cpu)
}

#[test]
fn ac6_runaway_threshold() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![docker(pct(RUNAWAY_CORE_PCT))]);
    let r = s.run_with_snapshots(0, f - 5);
    assert!(!has(&r, &runaway()));
    let r = s.run_with_snapshots(f, f + 5);
    assert!(has(&r, &runaway()), "{:?}", kinds(&r));
    assert_eq!(r.dims.cpu.level, Level::Strained);
    assert_eq!(r.cpu_hot_apps, vec!["com.docker.docker".to_owned()]);
    let mut s = Stream::new();
    s.apps = Some(vec![docker(8.99)]);
    assert!(!has(&s.run_with_snapshots(0, 2 * f), &runaway()));
}

#[test]
fn ac6_frontmost_breaks_the_streak() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    s.run_with_snapshots(0, 100);
    s.sample.front_pids = vec![500];
    s.at(105);
    s.sample.front_pids = vec![];
    // The streak restarts at the snapshot after 120 (the one at 120 saw it frontmost).
    assert!(!has(&s.run_with_snapshots(110, 120 + f), &runaway()));
    assert!(has(&s.run_with_snapshots(120 + f + 5, 150 + f), &runaway()));
}

#[cfg(target_os = "macos")]
#[test]
fn ac6_own_rows_and_hosts() {
    let f = RUNAWAY_FOR.as_secs();
    let yes = app("own:exe:/usr/bin/yes", "yes", 900, GB, 9.0);
    let terminal = app("com.apple.Terminal", "Terminal", 800, GB, 0.0);
    let finder = app("com.apple.finder", "Finder", 700, GB, 0.0);
    let own = ReasonKind::CpuRunaway {
        key: yes.key.clone(),
    };
    // A host frontmost: the own row counts as watched.
    let mut s = Stream::new();
    s.apps = Some(vec![yes.clone(), terminal.clone()]);
    s.sample.front_pids = vec![800];
    assert!(!has(&s.run_with_snapshots(0, f + 60), &own));
    // A non-host frontmost: reason.
    let mut s = Stream::new();
    s.apps = Some(vec![yes.clone(), terminal.clone(), finder]);
    s.sample.front_pids = vec![700];
    assert!(has(&s.run_with_snapshots(0, f + 30), &own));
    // An own row with a window of its own (the Android emulator) in front.
    let mut s = Stream::new();
    s.apps = Some(vec![yes, terminal]);
    s.sample.front_pids = vec![900];
    assert!(!has(&s.run_with_snapshots(0, f + 60), &own));
}

#[test]
fn ac6_snapshot_gap_and_same_snapshot() {
    let f = RUNAWAY_FOR.as_secs();
    let gap = MAX_SNAPSHOT_GAP.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    s.take_snapshot(0);
    // The same snapshot on many fast steps advances nothing.
    let r = s.run(0, f + 60);
    assert!(!has(&r, &runaway()));
    // Snapshots every 30 s, then one gap of MAX_SNAPSHOT_GAP + 1 s: restart.
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    s.run_with_snapshots(0, 150);
    let after = 150 + gap + 1;
    let mut t = after;
    while t < after + f {
        s.take_snapshot(t);
        s.run(t, t + 25);
        t += 30;
    }
    assert!(!has(s.last.as_ref().unwrap(), &runaway()));
    s.take_snapshot(after + f);
    assert!(has(s.at(after + f), &runaway()));
}

#[test]
fn ac6_two_apps_and_hot_frontmost() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    let chrome = app("com.google.chrome", "Chrome", 600, GB, 9.5);
    s.apps = Some(vec![docker(9.0), app("com.a.b", "B", 501, GB, 9.0), chrome]);
    s.sample.front_pids = vec![600];
    let r = s.run_with_snapshots(0, f + 30);
    let runaways = r
        .reasons
        .iter()
        .filter(|x| matches!(x.kind, ReasonKind::CpuRunaway { .. }))
        .count();
    assert_eq!(runaways, 2);
    assert_eq!(
        r.cpu_hot_apps,
        vec![
            "com.a.b".to_owned(),
            "com.docker.docker".into(),
            "com.google.chrome".into()
        ]
    );
}

/// SPEC-0031 AC-7: nobody is called a background app while the system cannot say
/// which app is in front. The processor is still busy, by the same app.
#[test]
fn unknown_front_keeps_r6_quiet() {
    let f = RUNAWAY_FOR.as_secs();
    for known in [true, false] {
        let mut s = Stream::new();
        s.apps = Some(vec![docker(60.0)]);
        s.sample.cpu.total_pct = CPU_BUSY_PCT;
        s.sample.front_known = known;
        let r = s.run_with_snapshots(0, 2 * f);
        assert_eq!(has(&r, &runaway()), known);
        assert_eq!(r.cpu_hot_apps, vec!["com.docker.docker".to_owned()]);
        let busy = r.reasons.iter().find(|x| x.kind == ReasonKind::CpuBusy);
        assert_eq!(busy.unwrap().culprits[0].name, "Docker");
    }
    // One such sample since the last snapshot is enough to start over.
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    s.run_with_snapshots(0, 100);
    s.sample.front_known = false;
    s.at(105);
    s.sample.front_known = true;
    assert!(!has(&s.run_with_snapshots(110, 120 + f), &runaway()));
    assert!(has(&s.run_with_snapshots(120 + f + 5, 150 + f), &runaway()));
}

/// SPEC-0031 AC-7: an active reason ends after its hold, and comes back only
/// after the full time.
#[test]
fn front_becoming_unknown_ends_r6() {
    let f = RUNAWAY_FOR.as_secs();
    let hold = EXIT_HOLD.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![docker(9.0)]);
    assert!(has(&s.run_with_snapshots(0, f), &runaway()));
    s.sample.front_known = false;
    let unknown = f + 30;
    let r = s.run_with_snapshots(f + 5, unknown + hold - 5);
    assert!(has(&r, &runaway()), "the normal hold");
    let known_again = unknown + hold;
    assert!(!has(
        &s.run_with_snapshots(known_again, known_again),
        &runaway()
    ));
    s.sample.front_known = true;
    let r = s.run_with_snapshots(known_again + 5, known_again + f);
    assert!(!has(&r, &runaway()), "not the short way back");
    let r = s.run_with_snapshots(known_again + f + 5, known_again + f + 30);
    assert!(has(&r, &runaway()));
}
