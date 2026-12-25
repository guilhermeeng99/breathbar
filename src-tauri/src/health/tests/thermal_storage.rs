//! AC-7 to AC-9: thermal and power, the storage band machine, uptime.

use super::*;
use crate::health::rules::{by_real_free, storage_next};
use crate::health::thresholds::{
    MEM_WARN_FOR, STORAGE_CRITICAL_AVAILABLE, STORAGE_CRITICAL_EXIT_AVAILABLE,
    STORAGE_CRITICAL_EXIT_REAL_FREE, STORAGE_CRITICAL_REAL_FREE, STORAGE_LOW_AVAILABLE,
    STORAGE_LOW_EXIT_AVAILABLE, UPTIME_HINT_SECS,
};
use crate::health::{Severity, StorageLevel};

/// A stream with memory Strained (Warn held 60 s) at its last step.
fn strained_memory() -> Stream {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, MEM_WARN_FOR.as_secs());
    s
}

#[test]
fn ac7_thermal_and_power() {
    let mut s = Stream::new();
    s.sample.thermal = ThermalState::Fair;
    let r = s.at(0).clone();
    assert_eq!((r.dims.thermal.level, r.verdict), (Level::Ok, Level::Ok));
    assert!(r.reasons.is_empty());

    let mut s = strained_memory();
    s.sample.thermal = ThermalState::Fair;
    s.sample.low_power = true;
    let r = s.at(65).clone();
    assert_eq!(kinds(&r), vec!["MemoryPressure", "Warm", "LowPower"]);

    let mut s = Stream::new();
    s.sample.thermal = ThermalState::Serious;
    let r = s.at(0).clone();
    assert_eq!(
        (r.dims.thermal.level, kinds(&r)),
        (Level::Strained, vec!["Hot"])
    );
    s.sample.thermal = ThermalState::Nominal;
    assert_eq!(s.at(5).dims.thermal.level, Level::Ok, "no hold");
    s.sample.thermal = ThermalState::Critical;
    let r = s.at(10).clone();
    assert_eq!(
        (r.verdict, r.reasons[0].severity),
        (Level::Critical, Severity::Critical)
    );
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn ac8_band_machine() {
    use StorageLevel::{Critical, Low, Ok};
    let plenty = 100 * GB;
    let cases = [
        (Ok, STORAGE_LOW_AVAILABLE, plenty, Ok),
        (Ok, STORAGE_LOW_AVAILABLE - 1, plenty, Low),
        (Low, STORAGE_LOW_EXIT_AVAILABLE - 1, plenty, Low),
        (Low, STORAGE_LOW_EXIT_AVAILABLE, plenty, Ok),
        (Ok, STORAGE_CRITICAL_AVAILABLE - 1, plenty, Critical),
        (Low, STORAGE_CRITICAL_AVAILABLE - 1, plenty, Critical),
        (Ok, 400 * GB, STORAGE_CRITICAL_REAL_FREE - 1, Critical),
        (
            Low,
            STORAGE_LOW_AVAILABLE - 1,
            STORAGE_CRITICAL_REAL_FREE - 1,
            Critical,
        ),
        (
            Critical,
            STORAGE_CRITICAL_EXIT_AVAILABLE - 1,
            plenty,
            Critical,
        ),
        (
            Critical,
            STORAGE_CRITICAL_EXIT_AVAILABLE,
            STORAGE_CRITICAL_EXIT_REAL_FREE - 1,
            Critical,
        ),
        (
            Critical,
            STORAGE_CRITICAL_EXIT_AVAILABLE,
            STORAGE_CRITICAL_EXIT_REAL_FREE,
            Low,
        ),
        (Critical, STORAGE_LOW_EXIT_AVAILABLE, plenty, Ok),
    ];
    for (from, available, real_free, to) in cases {
        let d = disk(available, real_free);
        assert_eq!(
            storage_next(from, Some(&d)),
            to,
            "{from:?} {available} {real_free}"
        );
    }
    assert_eq!(storage_next(Low, None), Low, "None keeps the state");
    assert!(by_real_free(Critical, &disk(400 * GB, 3 * GB)));
    assert!(!by_real_free(Critical, &disk(4 * GB, 3 * GB)));
    // 10–15 GB exit zone: the real-free wording only while real free < 7 GB.
    let zone = STORAGE_CRITICAL_AVAILABLE + 2 * GB;
    assert!(!by_real_free(
        Critical,
        &disk(zone, STORAGE_CRITICAL_EXIT_REAL_FREE)
    ));
    assert!(by_real_free(
        Critical,
        &disk(zone, STORAGE_CRITICAL_EXIT_REAL_FREE - 1)
    ));
}

/// R7, R9 and R11 display times are written on entry: a republish with a
/// sub-second `now`/`wall` offset and a wake (wall advances, `Instant` does
/// not) leave every `since_wall` as it was (§3.4, AC-12).
#[test]
fn stateless_since_wall_is_written_once() {
    let mut s = Stream::new();
    s.sample.thermal = ThermalState::Serious;
    s.sample.low_power = true;
    s.sample.uptime_secs = UPTIME_HINT_SECS + 1;
    let since = |r: &HealthReport| {
        let mut v: Vec<(&'static str, u64)> = r
            .reasons
            .iter()
            .map(|x| (x.kind.name(), x.since_wall))
            .collect();
        v.sort();
        v
    };
    let first = since(s.at(0));
    assert_eq!(
        first,
        vec![("Hot", WALL0), ("LongUptime", WALL0), ("LowPower", WALL0)]
    );
    // Same sample, 900 ms later by `Instant`, but `wall` already ticked over.
    let now = s.t(0) + Duration::from_millis(900);
    let r = s.engine.step(&s.sample, None, None, now, WALL0 + 1);
    assert_eq!(since(&r), first, "no 1 s jitter");
    // A one-hour sleep: new epoch, `Instant` +10 s, wall +3610 s.
    s.sample.epoch += 1;
    s.sample.at = s.t(10);
    let r = s.engine.step(&s.sample, None, None, s.t(10), WALL0 + 3610);
    assert_eq!(since(&r), first, "no drift across a sleep");
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn ac8_engine_storage() {
    let mut s = Stream::new();
    s.sample.disk = None;
    let r = s.at(0).clone();
    assert_eq!(
        (r.dims.storage.level, r.verdict),
        (StorageLevel::Ok, Level::Ok)
    );
    assert!(r.reasons.is_empty());
    s.sample.disk = Some(disk(400 * GB, 3 * GB));
    let r = s.at(5).clone();
    assert_eq!(kinds(&r), vec!["DiskFull"]);
    assert!(r.reasons[0].by_real_free);
    assert_eq!(r.reasons[0].value, Some(3 * GB));
    s.sample.disk = Some(disk(4 * GB, 4 * GB));
    let r = s.at(10).clone();
    assert!(!r.reasons[0].by_real_free);
    assert_eq!(r.reasons[0].value, Some(4 * GB));
    s.sample.disk = Some(disk(20 * GB, 20 * GB));
    let r = s.at(15).clone();
    assert_eq!(
        (r.dims.storage.level, kinds(&r)),
        (StorageLevel::Low, vec!["DiskLow"])
    );
    assert_eq!(r.verdict, Level::Strained);
}

#[test]
fn ac9_uptime() {
    let mut s = strained_memory();
    s.sample.uptime_secs = UPTIME_HINT_SECS + 1;
    let r = s.at(65).clone();
    let up = r
        .reasons
        .iter()
        .find(|x| x.kind == ReasonKind::LongUptime)
        .unwrap();
    assert_eq!(up.value, Some(14));
    let mut s = strained_memory();
    s.sample.uptime_secs = UPTIME_HINT_SECS;
    assert!(!has(s.at(65), &ReasonKind::LongUptime));
    let mut s = Stream::new();
    s.sample.uptime_secs = 30 * 86_400;
    assert!(s.at(0).reasons.is_empty(), "verdict Ok: none");
}
