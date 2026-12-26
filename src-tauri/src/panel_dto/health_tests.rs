//! SPEC-0010 AC-1–AC-4: mapping, golden JSON, the shown report, fixture rules.

use std::cmp::Reverse;
use std::time::Instant;

use serde_json::Value;

use super::*;
use crate::health::causes::Cause;
use crate::health::tests::{Stream, app, snapshot};
use crate::panel_dto::{PanelSnapshot, build};
use crate::tray::shown_report;

const GOLDEN: &str = include_str!("../../../src/test/fixtures/health-dto.json");
const AT_UNIX: u64 = 1_800_000_000;
const GIB: u64 = 1 << 30;

fn app_culprit(key: &str, name: &str, memory_bytes: u64, cpu_pct: f32) -> Culprit {
    Culprit {
        key: CulpritKey::App(key.into()),
        name: name.into(),
        memory_bytes,
        cpu_pct,
        cause: None,
    }
}

/// An Ok report from the engine with the given verdict and reasons.
fn report(verdict: Level, since: u64, reasons: Vec<Reason>) -> HealthReport {
    let mut s = Stream::new();
    let mut r = s.at(0).clone();
    r.verdict = verdict;
    r.since = since;
    r.reasons = reasons;
    r
}

/// The report behind `health-dto.json` (§3.2).
fn golden_report() -> HealthReport {
    let system = Culprit {
        key: CulpritKey::System,
        name: String::new(),
        memory_bytes: 3_650_722_202,
        cpu_pct: 0.0,
        cause: Some(Cause {
            id: CauseId::Spotlight,
            certainty: Certainty::Probable,
        }),
    };
    let mut swapping = Reason::plain(
        ReasonKind::Swapping,
        Severity::Critical,
        Dimension::Memory,
        AT_UNIX - 240,
    )
    .with_culprits(vec![
        app_culprit("com.google.Chrome", "Google Chrome", 6_550_000_000, 12.25),
        system,
    ]);
    swapping.value = Some(8 * GIB);
    let mut full = Reason::plain(
        ReasonKind::DiskFull,
        Severity::Critical,
        Dimension::Storage,
        AT_UNIX - 600,
    );
    full.value = Some(3_000_000_000);
    full.by_real_free = true;
    let runaway = Reason::plain(
        ReasonKind::CpuRunaway {
            key: "com.docker.docker".into(),
        },
        Severity::Strained,
        Dimension::Cpu,
        AT_UNIX - 420,
    )
    .with_culprits(vec![app_culprit(
        "com.docker.docker",
        "Docker",
        4 * GIB,
        35.5,
    )]);
    report(
        Level::Critical,
        AT_UNIX - 240,
        vec![swapping, full, runaway],
    )
}

/// AC-1: every kind, severity, dimension, cause and certainty; culprit keys;
/// `app_key` only on `CpuRunaway`; order kept.
#[test]
fn maps_every_variant() {
    let kinds = [
        (ReasonKind::MemoryPressure, "memoryPressure"),
        (ReasonKind::SwapGrowth, "swapGrowth"),
        (ReasonKind::Swapping, "swapping"),
        (ReasonKind::DiskFull, "diskFull"),
        (ReasonKind::DiskLow, "diskLow"),
        (ReasonKind::DiskForecast, "diskForecast"),
        (ReasonKind::Hot, "hot"),
        (ReasonKind::Warm, "warm"),
        (ReasonKind::LowPower, "lowPower"),
        (ReasonKind::CpuBusy, "cpuBusy"),
        (ReasonKind::CpuRunaway { key: "k".into() }, "cpuRunaway"),
        (ReasonKind::LongUptime, "longUptime"),
    ];
    let severities = [
        (Severity::Info, "info"),
        (Severity::Strained, "strained"),
        (Severity::Critical, "critical"),
    ];
    let dims = [
        (Dimension::Memory, "memory"),
        (Dimension::Storage, "storage"),
        (Dimension::Thermal, "thermal"),
        (Dimension::Cpu, "cpu"),
        (Dimension::Uptime, "uptime"),
    ];
    let reasons: Vec<Reason> = kinds
        .iter()
        .enumerate()
        .map(|(i, (kind, _))| {
            let mut r = Reason::plain(
                kind.clone(),
                severities[i % 3].0,
                dims[i % 5].0,
                100 + i as u64,
            );
            r.value = (i % 2 == 0).then_some(i as u64);
            r.by_real_free = i == 3;
            r
        })
        .collect();
    let dto = HealthReportDto::from_report(&report(Level::Strained, 42, reasons));
    assert_eq!(dto.verdict, LevelDto::Strained);
    assert_eq!(dto.since_unix, 42);
    let v = serde_json::to_value(&dto).unwrap();
    for (i, (_, name)) in kinds.iter().enumerate() {
        let r = &v["reasons"][i];
        assert_eq!(r["kind"], *name);
        assert_eq!(r["severity"], severities[i % 3].1);
        assert_eq!(r["dimension"], dims[i % 5].1);
        assert_eq!(r["sinceUnix"], 100 + i as u64);
        assert_eq!(r["byRealFree"], i == 3);
        let value = (i % 2 == 0).then_some(i as u64);
        assert_eq!(r["value"], serde_json::json!(value));
        let app_key = (*name == "cpuRunaway").then_some("k");
        assert_eq!(r["appKey"], serde_json::json!(app_key), "{name}");
    }

    use {CauseId as I, Certainty as C};
    let causes = [
        (I::Spotlight, "spotlight", C::Measured, "measured"),
        (I::Photos, "photos", C::Probable, "probable"),
        (I::ICloud, "icloud", C::Measured, "measured"),
        (I::TimeMachine, "timeMachine", C::Probable, "probable"),
        (I::MacosUpdate, "macosUpdate", C::Measured, "measured"),
    ];
    for (id, name, certainty, word) in causes {
        let mut c = app_culprit("a", "A", 1, 0.5);
        c.cause = Some(Cause { id, certainty });
        let v = serde_json::to_value(CulpritDto::from(&c)).unwrap();
        assert_eq!(
            (&v["cause"]["id"], &v["cause"]["certainty"]),
            (&name.into(), &word.into())
        );
    }

    let golden = HealthReportDto::from_report(&golden_report());
    let culprits = &golden.reasons[0].culprits;
    assert_eq!(culprits[0].key.as_deref(), Some("com.google.Chrome"));
    assert_eq!(culprits[1].key, None);
    assert_eq!(culprits[1].name, "");
    let kinds: Vec<ReasonKindDto> = golden.reasons.iter().map(|r| r.kind).collect();
    use ReasonKindDto as K;
    assert_eq!(kinds, [K::Swapping, K::DiskFull, K::CpuRunaway]);
}

/// AC-2: through the string, as IPC sends it; and back.
#[test]
fn golden_json() {
    let dto = HealthReportDto::from_report(&golden_report());
    let sent: Value = serde_json::from_str(&serde_json::to_string(&dto).unwrap()).unwrap();
    let file: Value = serde_json::from_str(GOLDEN).unwrap();
    assert_eq!(sent, file);
    let back: HealthReportDto = serde_json::from_str(GOLDEN).unwrap();
    assert_eq!(back, dto);
    // Every cpuPct is an exact binary fraction (quarters here).
    let exact = |c: &CulpritDto| (f64::from(c.cpu_pct) * 4.0).fract() == 0.0;
    assert!(dto.reasons.iter().flat_map(|r| &r.culprits).all(exact));
}

/// AC-3: `build` maps the shown report; a forced Strained level gives one
/// `memoryPressure` reason with the real top memory apps.
#[test]
fn build_uses_the_shown_report() {
    let mut s = Stream::new();
    let real = s.at(0).clone();
    let procs = snapshot(
        Instant::now(),
        vec![
            app("com.test.big", "Big", 10, 900 << 20, 1.0),
            app("com.test.mid", "Mid", 11, 500 << 20, 2.0),
            app("com.test.small", "Small", 12, 100 << 20, 3.0),
        ],
    );
    let snap = build(
        &s.sample,
        Some(&procs),
        false,
        &real,
        1,
        &crate::quit::QuitInputs::test(),
        &crate::privacy::AccessState::default(),
        crate::panel_dto::storage_scan::ScanInput {
            scan: &crate::storage_scan::ScanState::default(),
            ctx: None,
        },
    );
    assert_eq!(snap.health, HealthReportDto::from_report(&real));

    let shown = shown_report(Some(Level::Strained), &real, Some(&procs));
    let snap = build(
        &s.sample,
        Some(&procs),
        false,
        &shown,
        2,
        &crate::quit::QuitInputs::test(),
        &crate::privacy::AccessState::default(),
        crate::panel_dto::storage_scan::ScanInput {
            scan: &crate::storage_scan::ScanState::default(),
            ctx: None,
        },
    );
    assert_eq!(snap.health.verdict, LevelDto::Strained);
    assert_eq!(snap.health.reasons.len(), 1);
    let reason = &snap.health.reasons[0];
    assert_eq!(reason.kind, ReasonKindDto::MemoryPressure);
    let keys: Vec<Option<&str>> = reason.culprits.iter().map(|c| c.key.as_deref()).collect();
    assert_eq!(keys, [Some("com.test.big"), Some("com.test.mid")]);
    // SPEC-0029 §3.4: the forced reason is the Memory card's too.
    assert_eq!(snap.usage.memory_reason.as_ref(), Some(reason));
    assert_eq!(snap.usage.cpu_reason, None);
    assert!(!snap.usage.memory_easing && !snap.usage.cpu_easing);
}

/// SPEC-0029 §3.4: each card gets its own reason and its own "easing".
#[test]
fn each_card_gets_its_own_lead() {
    use crate::health::{Lead, Leading};
    let lead = |kind, dimension, easing| {
        let reason = Reason::plain(kind, Severity::Strained, dimension, AT_UNIX);
        Some(Lead { reason, easing })
    };
    let sample = Stream::new().sample;
    for easing in [true, false] {
        let mut r = report(Level::Strained, AT_UNIX, Vec::new());
        r.leading = Leading {
            memory: lead(ReasonKind::Swapping, Dimension::Memory, easing),
            cpu: lead(ReasonKind::CpuBusy, Dimension::Cpu, !easing),
        };
        let u = super::super::usage::build(&sample, &r);
        let kind = |r: &Option<ReasonDto>| r.as_ref().map(|r| r.kind);
        assert_eq!(kind(&u.memory_reason), Some(ReasonKindDto::Swapping));
        assert_eq!(kind(&u.cpu_reason), Some(ReasonKindDto::CpuBusy));
        assert_eq!((u.memory_easing, u.cpu_easing), (easing, !easing));
    }
}

/// SPEC-0007 §3.7–§3.8's rules for one snapshot.
fn check_rules(name: &str, snap: &PanelSnapshot) {
    let h = &snap.health;
    assert!(h.reasons.len() <= 3, "{name}: more than 3 reasons");
    assert_eq!(
        h.reasons.is_empty(),
        h.verdict == LevelDto::Ok,
        "{name}: empty ⇔ Ok"
    );
    if let Some(first) = h.reasons.first() {
        assert_ne!(first.severity, SeverityDto::Info, "{name}: first is Info");
    }
    for pair in h.reasons.windows(2) {
        // Declaration order: severity ascending (so reversed), dimension. Then
        // a live cause before a held one, which the DTO does not say.
        let key = |r: &ReasonDto| (Reverse(r.severity as u8), r.dimension as u8);
        assert!(key(&pair[0]) <= key(&pair[1]), "{name}: order");
    }
    for r in &h.reasons {
        let has_cause = r.culprits.first().is_some_and(|c| c.cause.is_some());
        assert_eq!(r.temporary, has_cause, "{name}: temporary");
        assert_eq!(
            r.app_key.is_some(),
            r.kind == ReasonKindDto::CpuRunaway,
            "{name}: appKey"
        );
    }
    // SPEC-0029 §3.4: a card has a reason exactly when its level is not Ok.
    let u = &snap.usage;
    for (level, reason, easing, dimension) in [
        (
            u.memory_level,
            &u.memory_reason,
            u.memory_easing,
            DimensionDto::Memory,
        ),
        (u.cpu_level, &u.cpu_reason, u.cpu_easing, DimensionDto::Cpu),
    ] {
        assert_eq!(reason.is_some(), level != LevelDto::Ok, "{name}: lead");
        assert!(reason.is_some() || !easing, "{name}: easing");
        assert!(
            reason.iter().all(|r| r.dimension == dimension),
            "{name}: lead"
        );
    }
    check_disk_rules(name, snap);
}

/// The disk wording follows `health::rules::by_real_free` (regression for the
/// diskFull fixtures that had `byRealFree` with 4 GB available, SPEC-0013 §8).
fn check_disk_rules(name: &str, snap: &PanelSnapshot) {
    use crate::health::thresholds::{STORAGE_CRITICAL_AVAILABLE, STORAGE_CRITICAL_EXIT_REAL_FREE};
    if let Some(s) = &snap.storage
        && s.by_real_free
    {
        assert!(
            s.available >= STORAGE_CRITICAL_AVAILABLE
                && s.real_free < STORAGE_CRITICAL_EXIT_REAL_FREE,
            "{name}: storage.byRealFree needs available ≥ 10 GB and realFree < 7 GB"
        );
    }
    let disk = [ReasonKindDto::DiskLow, ReasonKindDto::DiskFull];
    for r in snap
        .health
        .reasons
        .iter()
        .filter(|r| disk.contains(&r.kind))
    {
        let Some(s) = &snap.storage else {
            continue;
        };
        assert_eq!(r.by_real_free, s.by_real_free, "{name}: byRealFree");
        let shown = if r.by_real_free {
            s.real_free
        } else {
            s.available
        };
        assert_eq!(r.value, Some(shown), "{name}: disk reason value");
    }
}

/// §3.3's table: verdict and reason kinds of each `snapshot-health-*.json`.
fn expected(name: &str) -> Option<(LevelDto, Vec<ReasonKindDto>)> {
    use ReasonKindDto as K;
    Some(match name {
        "snapshot-health-memory.json" => (
            LevelDto::Critical,
            vec![K::Swapping, K::CpuRunaway, K::LongUptime],
        ),
        "snapshot-health-cpu.json" => (LevelDto::Strained, vec![K::CpuBusy, K::Warm, K::LowPower]),
        "snapshot-health-disk.json" => (LevelDto::Strained, vec![K::DiskLow, K::DiskForecast]),
        "snapshot-health-diskfull.json" => (LevelDto::Critical, vec![K::DiskFull]),
        "snapshot-health-hot.json" => (LevelDto::Critical, vec![K::Hot]),
        "snapshot-health-long.json" => (LevelDto::Strained, vec![K::MemoryPressure]),
        _ => return None,
    })
}

/// AC-4: every `snapshot-*.json` follows the engine's rules and round-trips;
/// each health fixture has §3.3's verdict, kinds and `atUnix`.
#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn fixtures_follow_the_rules() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/test/fixtures");
    let (mut health, mut all) = (0, 0);
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("snapshot-") || !name.ends_with(".json") {
            continue;
        }
        all += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        let snap: PanelSnapshot =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let back: Value = serde_json::from_str(&serde_json::to_string(&snap).unwrap()).unwrap();
        let original: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back, original, "{name}: round trip");
        check_rules(&name, &snap);
        if name.starts_with("snapshot-health-") {
            health += 1;
            let (verdict, kinds) = expected(&name).unwrap_or_else(|| panic!("{name}: not in §3.3"));
            assert_eq!(snap.health.verdict, verdict, "{name}");
            let got: Vec<ReasonKindDto> = snap.health.reasons.iter().map(|r| r.kind).collect();
            assert_eq!(got, kinds, "{name}");
            assert_eq!(snap.at_unix, AT_UNIX, "{name}");
        }
    }
    assert_eq!(health, 6);
    assert!(all >= 10, "{all} snapshot files");
}
