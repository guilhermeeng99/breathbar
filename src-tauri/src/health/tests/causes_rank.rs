//! AC-13 (culprits and causes), AC-14 (dictionary entries), AC-15 (ranking).

#[cfg(target_os = "macos")]
use std::collections::HashSet;

use super::*;
#[cfg(target_os = "macos")]
use crate::health::causes::{
    Cause, CauseId, Certainty, DICTIONARY, PRESENCE_NAMES, measured_cause, presence_cause,
};
use crate::health::causes::{CulpritKey, cpu_culprits, memory_culprits};
use crate::health::rank::{Reason, compare, rank};
#[cfg(target_os = "macos")]
use crate::health::thresholds::MEM_WARN_FOR;
use crate::health::thresholds::{CPU_BUSY_FOR, MAX_REASONS, STORAGE_LOW_AVAILABLE};
use crate::health::{Dimension, Severity};

const MB: u64 = 1_000_000;

fn snap_with(apps: Vec<AppUsage>, system: u64) -> ProcessSnapshot {
    ProcessSnapshot {
        system_bucket_bytes: system,
        ..snapshot(Stream::new().base, apps)
    }
}

#[test]
fn ac13_memory_and_cpu_culprits() {
    let apps = vec![
        app("com.google.chrome", "Chrome", 1, 3 * GB, 20.0),
        app("com.apple.xcode", "Xcode", 2, 2 * GB, 30.0),
        app("com.a", "A", 3, GB, 1.0),
    ];
    let p = snap_with(apps.clone(), 4 * GB);
    let m = memory_culprits(&p, 60.0, None);
    assert_eq!(m.len(), 2);
    assert_eq!(
        (m[0].key.clone(), m[0].memory_bytes),
        (CulpritKey::System, 4 * GB)
    );
    assert_eq!(m[1].name, "Chrome");
    // CPU bucket = total − readable (51%) clamped at 0.
    let c = cpu_culprits(&p, 90.0, None);
    assert_eq!((c.len(), c[0].key.clone()), (1, CulpritKey::System));
    assert!((c[0].cpu_pct - 39.0).abs() < 1e-4);
    let c = cpu_culprits(&p, 40.0, None);
    assert_eq!(c[0].name, "Xcode", "bucket clamped at 0");
    // A tie: apps by key, System last.
    let tie = snap_with(
        vec![app("b", "B", 1, GB, 0.0), app("a", "A", 2, GB, 0.0)],
        GB,
    );
    let keys: Vec<CulpritKey> = memory_culprits(&tie, 0.0, None)
        .into_iter()
        .map(|c| c.key)
        .collect();
    assert_eq!(
        keys,
        vec![CulpritKey::App("a".into()), CulpritKey::App("b".into())]
    );
}

/// The names are those of macOS.
#[cfg(target_os = "macos")]
#[test]
fn ac13_measured_causes() {
    let mdw = app(
        "exe:/System/Library/Frameworks/CoreServices.framework/Frameworks/Metadata.framework/Versions/A/Support/mdworker_shared",
        "mdworker_shared",
        1,
        5 * GB,
        0.0,
    );
    let p = snap_with(
        vec![mdw, app("exe:/usr/libexec/cloudd", "cloudd", 2, GB, 0.0)],
        0,
    );
    let m = memory_culprits(&p, 0.0, None);
    let spot = Cause {
        id: CauseId::Spotlight,
        certainty: Certainty::Measured,
    };
    assert_eq!(m[0].cause, Some(spot));
    assert_eq!(m[1].cause.map(|c| c.id), Some(CauseId::ICloud));
    // The engine marks the reason temporary.
    let mut s = Stream::new();
    s.apps = Some(p.apps.clone());
    s.sample.memory.pressure = PressureLevel::Warn;
    s.take_snapshot(0);
    let r = s.run(0, MEM_WARN_FOR.as_secs());
    assert!(r.reasons[0].temporary);
}

#[cfg(target_os = "macos")]
fn presence(first: Vec<(i32, String)>, later: Vec<(i32, String)>, system: u64) -> HealthReport {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    let mut p = snap_with(vec![app("com.a", "A", 1, GB, 0.0)], system);
    p.present_system = first;
    s.snap = Some(p.clone());
    s.run(0, 30);
    p.at = s.t(30);
    p.present_system = later;
    s.snap = Some(p);
    s.run(35, MEM_WARN_FOR.as_secs())
}

/// The names are those of macOS.
#[cfg(target_os = "macos")]
#[test]
fn ac13_presence_causes() {
    let mds = |pid| (pid, "mds_stores".to_owned());
    let r = presence(vec![], vec![mds(4242)], 5 * GB);
    let system = &r.reasons[0].culprits[0];
    assert_eq!(system.key, CulpritKey::System);
    assert_eq!(
        system.cause,
        Some(Cause {
            id: CauseId::Spotlight,
            certainty: Certainty::Probable
        })
    );
    assert!(r.reasons[0].temporary);
    let r = presence(vec![mds(4242)], vec![mds(4242)], 5 * GB);
    assert_eq!(
        r.reasons[0].culprits[0].cause, None,
        "present since the first snapshot"
    );
    // System not among the named culprits (2 apps above it).
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    let mut p = snap_with(
        vec![
            app("com.a", "A", 1, 3 * GB, 0.0),
            app("com.b", "B", 2, 2 * GB, 0.0),
        ],
        GB,
    );
    s.snap = Some(p.clone());
    s.run(0, 30);
    p.at = s.t(30);
    p.present_system = vec![mds(4242)];
    s.snap = Some(p);
    let r = s.run(35, MEM_WARN_FOR.as_secs());
    assert!(r.reasons[0].culprits.iter().all(|c| c.cause.is_none()));
    // Order rule: Spotlight before Time Machine.
    let base = HashSet::new();
    let both = vec![(10, "backupd".to_owned()), (11, "mds".to_owned())];
    assert_eq!(presence_cause(&both, &base), Some(CauseId::Spotlight));
    // No snapshot → no culprits.
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    assert!(
        s.run(0, MEM_WARN_FOR.as_secs()).reasons[0]
            .culprits
            .is_empty()
    );
}

/// AC-14: one case per dictionary entry of macOS.
#[cfg(target_os = "macos")]
#[test]
fn ac14_dictionary_entries() {
    let measured = [
        ("mdworker_shared", CauseId::Spotlight),
        ("photoanalysisd", CauseId::Photos),
        ("mediaanalysisd", CauseId::Photos),
        ("bird", CauseId::ICloud),
        ("cloudd", CauseId::ICloud),
        ("fileproviderd", CauseId::ICloud),
    ];
    for (name, id) in measured {
        for key in [
            format!("exe:/System/Library/x/{name}"),
            format!("name:{name}"),
            format!("own:exe:/usr/libexec/{name}"),
            format!("own:name:{name}"),
        ] {
            assert_eq!(measured_cause(&key), Some(id), "{key}");
        }
    }
    assert_eq!(
        measured_cause("com.apple.mdworker_shared"),
        None,
        "bundle rows never match"
    );
    assert_eq!(
        measured_cause("exe:/usr/bin/birdx"),
        None,
        "exact names only"
    );
    let presence = [
        ("mds", CauseId::Spotlight),
        ("mds_stores", CauseId::Spotlight),
        ("cloudd", CauseId::ICloud),
        ("backupd", CauseId::TimeMachine),
        ("softwareupdated", CauseId::MacosUpdate),
    ];
    for (name, id) in presence {
        let found = presence_cause(&[(99, name.to_owned())], &HashSet::new());
        assert_eq!(found, Some(id), "{name}");
        assert!(PRESENCE_NAMES.contains(&name));
    }
    let listed: usize = DICTIONARY.iter().map(|e| e.presence.len()).sum();
    assert_eq!(listed, PRESENCE_NAMES.len());
}

/// SPEC-0031 AC-1: the causes of the other systems are not in the Mac tables.
#[cfg(target_os = "macos")]
#[test]
fn mac_has_no_new_cause() {
    let ids: Vec<CauseId> = DICTIONARY.iter().map(|e| e.id).collect();
    assert_eq!(
        ids,
        [
            CauseId::Spotlight,
            CauseId::Photos,
            CauseId::ICloud,
            CauseId::TimeMachine,
            CauseId::MacosUpdate,
        ]
    );
}

fn reason(kind: ReasonKind, sev: Severity, dim: Dimension, since: u64) -> Reason {
    Reason::plain(kind, sev, dim, since)
}

#[test]
fn ac15_ranking() {
    use Dimension::*;
    use Severity::*;
    let live = |_: &Reason| false;
    let info = reason(ReasonKind::Warm, Info, Thermal, 0);
    let strained = reason(ReasonKind::CpuBusy, Strained, Cpu, 0);
    let critical = reason(ReasonKind::DiskFull, Critical, Storage, 9);
    let r = rank(
        vec![info.clone(), strained.clone(), critical.clone()],
        Level::Critical,
        live,
    );
    assert_eq!(r, vec![critical, strained.clone(), info]);
    // Storage before CPU at equal severity, end to end.
    let mut s = Stream::new();
    s.sample.disk = Some(disk(STORAGE_LOW_AVAILABLE - 1, 20 * GB));
    s.sample.cpu.total_pct = 100.0;
    let r = s.run(0, CPU_BUSY_FOR.as_secs());
    assert_eq!(kinds(&r), vec!["DiskLow", "CpuBusy"]);
    // Earlier since first; then kind order; then the culprit key.
    let early = reason(ReasonKind::SwapGrowth, Strained, Memory, 5);
    let late = reason(ReasonKind::MemoryPressure, Strained, Memory, 9);
    assert_eq!(compare(&early, &late, live), std::cmp::Ordering::Less);
    let held = |r: &Reason| r.kind == ReasonKind::SwapGrowth;
    assert_eq!(
        compare(&early, &late, held),
        std::cmp::Ordering::Greater,
        "over, and only held (SPEC-0029)"
    );
    // After severity and dimension: the first reason explains the icon.
    let held = |r: &Reason| r.dimension == Memory;
    for sev in [Critical, Strained] {
        let over = reason(ReasonKind::MemoryPressure, sev, Memory, 0);
        assert_eq!(compare(&over, &strained, held), std::cmp::Ordering::Less);
    }
    let a = reason(ReasonKind::MemoryPressure, Strained, Memory, 5);
    assert_eq!(compare(&a, &early, live), std::cmp::Ordering::Less);
    let run = |key: &str| {
        let kind = ReasonKind::CpuRunaway { key: key.into() };
        let c = crate::health::causes::app_culprit(&app(key, key, 1, MB, 9.0));
        reason(kind, Strained, Cpu, 0).with_culprits(vec![c])
    };
    let r = rank(vec![run("z"), run("b")], Level::Strained, live);
    assert_eq!(r[0].culprits[0].name, "b");
    // At most MAX_REASONS; none when Ok.
    let many = vec![strained.clone(); MAX_REASONS + 2];
    assert_eq!(rank(many.clone(), Level::Strained, live).len(), MAX_REASONS);
    assert!(rank(many, Level::Ok, live).is_empty());
}
