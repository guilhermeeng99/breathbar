//! SPEC-0007 AC-12 and AC-17; SPEC-0008 AC-12 (forecast in the engine).

use super::*;
use crate::health::thresholds::{CPU_BUSY_FOR, EXIT_HOLD, STORAGE_LOW_AVAILABLE};
use crate::health::{Dimension, Severity, StorageLevel};

#[test]
fn ac12_verdict_and_since() {
    let mut s = Stream::new();
    let r = s.at(0).clone();
    assert_eq!((r.verdict, r.since), (Level::Ok, WALL0));
    // Storage Low → Strained; `since` = that step's wall.
    s.sample.disk = Some(disk(STORAGE_LOW_AVAILABLE - 1, 20 * GB));
    let r = s.at(5).clone();
    assert_eq!((r.verdict, r.since), (Level::Strained, WALL0 + 5));
    assert_eq!(r.dims.storage.since_wall, WALL0 + 5);
    assert_eq!(r.dims.storage.since, s.t(5));
    assert_eq!(
        r.dims.memory.since_wall, WALL0,
        "unchanged dimensions keep theirs"
    );
    // A republish later with no level change keeps every display time.
    let again = s.republish(50).clone();
    assert_eq!(again.since, r.since);
    assert_eq!(again.dims, r.dims);
    assert_eq!(again.reasons[0].since_wall, r.reasons[0].since_wall);
    // The forecast argument does not touch them.
    s.forecast = Some(Forecast {
        days: 8,
        decline_per_day: GB,
    });
    let with = s.at(10).clone();
    assert_eq!((with.since, with.dims), (r.since, r.dims));
}

#[test]
fn ac12_cpu_busy_since_is_the_streak_start() {
    let f = CPU_BUSY_FOR.as_secs();
    let mut s = Stream::new();
    s.sample.cpu.total_pct = 100.0;
    s.run(0, f - 5);
    let r = s.at(f).clone();
    assert_eq!(r.reasons[0].kind, ReasonKind::CpuBusy);
    assert_eq!(r.reasons[0].since_wall, WALL0 + f - f, "wall − 120 s");
    assert_eq!(r.dims.cpu.since_wall, WALL0 + f);
}

#[test]
fn ac12_elevate_processes() {
    let mut s = Stream::new();
    s.sample.disk = Some(disk(STORAGE_LOW_AVAILABLE - 1, 20 * GB));
    assert!(!s.at(0).elevate_processes(), "storage Low alone");
    s.sample.disk = Some(disk(GB, GB));
    assert!(!s.at(5).elevate_processes(), "storage Critical alone");
    let mut s = Stream::new();
    assert!(!s.at(0).elevate_processes(), "all Ok");
    s.sample.thermal = ThermalState::Serious;
    assert!(s.at(5).elevate_processes(), "thermal");
    s.sample.thermal = ThermalState::Nominal;
    s.sample.cpu.total_pct = 100.0;
    s.run(10, 130);
    assert!(s.last.as_ref().unwrap().elevate_processes(), "cpu");
    s.sample.cpu.total_pct = 1.0;
    let r = s.run(135, 135 + EXIT_HOLD.as_secs() - 5);
    assert!(r.elevate_processes(), "during the exit hold");
    s.sample.memory.pressure = PressureLevel::Critical;
    assert!(s.run(320, 360).elevate_processes(), "memory");
}

fn forced_snapshot(s: &Stream) -> ProcessSnapshot {
    snapshot(
        s.t(0),
        vec![app("com.google.chrome", "Chrome", 1, 6 * GB, 3.0)],
    )
}

#[test]
fn ac17_forced_levels() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Critical;
    s.sample.disk = Some(disk(STORAGE_LOW_AVAILABLE - 1, 20 * GB));
    s.take_snapshot(0);
    let real = s.run(0, 60);
    assert_eq!(real.verdict, Level::Critical);
    let ok = real.forced(Level::Ok, s.snap.as_ref());
    assert_eq!(ok.verdict, Level::Ok);
    assert!(ok.reasons.is_empty());
    assert!(!ok.elevate_processes());
    assert_eq!(
        ok.dims.storage.level,
        StorageLevel::Low,
        "disk badge stays real"
    );

    let mut s = Stream::new();
    let calm = s.at(0).clone();
    let p = forced_snapshot(&s);
    for level in [Level::Strained, Level::Critical] {
        let f = calm.forced(level, Some(&p));
        assert_eq!(f.verdict, level);
        assert_eq!(f.reasons.len(), 1);
        assert_eq!(f.reasons[0].kind, ReasonKind::MemoryPressure);
        assert_eq!(f.reasons[0].culprits[0].name, "Chrome");
        assert!(f.elevate_processes());
    }
}

// --- SPEC-0008 AC-12 ---

fn forecast(days: u32) -> Option<Forecast> {
    Some(Forecast {
        days,
        decline_per_day: 2 * GB,
    })
}

#[test]
fn forecast_reason_is_info_only() {
    // (a) next to a real problem.
    let run = |f: Option<Forecast>| {
        let mut s = Stream::new();
        s.forecast = f;
        s.sample.disk = Some(disk(20 * GB, 20 * GB));
        s.sample.memory.pressure = PressureLevel::Warn;
        s.run(0, 60)
    };
    let with = run(forecast(8));
    let without = run(None);
    let r = with
        .reasons
        .iter()
        .find(|x| x.kind == ReasonKind::DiskForecast)
        .unwrap();
    assert_eq!(
        (r.severity, r.dimension, r.value),
        (Severity::Info, Dimension::Storage, Some(8))
    );
    assert_eq!(
        with.reasons.last().unwrap().kind,
        ReasonKind::DiskForecast,
        "ranks last"
    );
    let lv = |r: &HealthReport| {
        let d = r.dims;
        (
            r.verdict,
            d.memory.level,
            d.cpu.level,
            d.thermal.level,
            d.storage.level,
        )
    };
    assert_eq!(lv(&with), lv(&without));
    assert_eq!(with.elevate_processes(), without.elevate_processes());
    // (b) verdict Ok: no reasons, but the forecast is in the report.
    let mut s = Stream::new();
    s.forecast = forecast(10);
    let r = s.at(0).clone();
    assert!(r.reasons.is_empty());
    assert_eq!(r.forecast, forecast(10));
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn forecast_since_and_critical_gate() {
    let since = |r: &HealthReport| {
        r.reasons
            .iter()
            .find(|x| x.kind == ReasonKind::DiskForecast)
            .map(|x| x.since_wall)
    };
    // (c)
    let mut s = Stream::new();
    s.sample.disk = Some(disk(20 * GB, 20 * GB));
    s.forecast = forecast(8);
    assert_eq!(since(s.at(0)), Some(WALL0));
    s.forecast = forecast(7);
    assert_eq!(since(s.at(5)), Some(WALL0));
    s.forecast = None;
    assert_eq!(since(s.at(10)), None);
    s.forecast = forecast(7);
    assert_eq!(since(s.at(15)), Some(WALL0 + 15));
    // (d) Critical by hysteresis hides it; DiskFull stays; back at 16 GB.
    let mut s = Stream::new();
    s.sample.disk = Some(disk(9 * GB, 8 * GB));
    s.at(0);
    s.sample.disk = Some(disk(12 * GB, 8 * GB));
    s.forecast = forecast(2);
    let r = s.at(5).clone();
    assert_eq!(r.dims.storage.level, StorageLevel::Critical);
    assert_eq!(r.forecast, None);
    assert_eq!(kinds(&r), vec!["DiskFull"]);
    assert!(!r.reasons[0].by_real_free, "real free ≥ 7 GB");
    assert_eq!(r.reasons[0].value, Some(12 * GB));
    s.sample.disk = Some(disk(16 * GB, 8 * GB));
    let r = s.at(10).clone();
    assert_eq!(r.dims.storage.level, StorageLevel::Low);
    assert_eq!(r.forecast, forecast(2));
    assert_eq!(kinds(&r), vec!["DiskLow", "DiskForecast"]);
    // (e) forced keeps the forecast.
    assert_eq!(r.forced(Level::Critical, None).forecast, forecast(2));
}
