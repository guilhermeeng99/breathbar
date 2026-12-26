//! SPEC-0015 AC-9: `DimState.clearing` and `HealthReport.runaways`.

use super::*;
use crate::health::thresholds::{EXIT_HOLD, MEM_CRITICAL_FOR, RUNAWAY_FOR};
use crate::health::{Runaway, StorageLevel};

const HOLD: u64 = EXIT_HOLD.as_secs();

#[test]
fn clearing_follows_the_r2_exit_hold() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Critical;
    let r = s.run(0, MEM_CRITICAL_FOR.as_secs());
    assert_eq!(r.dims.memory.level, Level::Critical);
    assert!(!r.dims.memory.clearing, "R2 holds");
    // The 30 s spike ends: Critical is kept only by the exit hold.
    s.sample.memory.pressure = PressureLevel::Normal;
    let start = MEM_CRITICAL_FOR.as_secs() + 5;
    let r = s.run(start, start + HOLD - 5);
    assert_eq!(r.dims.memory.level, Level::Critical);
    assert!(r.dims.memory.clearing);
    let r = s.at(start + HOLD).clone();
    assert_eq!(r.dims.memory.level, Level::Ok);
    assert!(!r.dims.memory.clearing);
    // Back: holds again, not clearing.
    s.sample.memory.pressure = PressureLevel::Critical;
    let back = start + HOLD + 5;
    let r = s.run(back, back + MEM_CRITICAL_FOR.as_secs());
    assert!(r.dims.memory.level == Level::Critical && !r.dims.memory.clearing);
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn thermal_and_storage_never_clear() {
    let mut s = Stream::new();
    s.sample.thermal = ThermalState::Critical;
    s.sample.disk = Some(disk(5 * GB, 4 * GB));
    let r = s.run(0, 60);
    assert_eq!(r.dims.thermal.level, Level::Critical);
    assert_eq!(r.dims.storage.level, StorageLevel::Critical);
    s.sample.thermal = ThermalState::Nominal;
    s.sample.disk = Some(disk(210 * GB, 200 * GB));
    for t in [65, 70, 300] {
        let r = s.at(t);
        assert!(!r.dims.thermal.clearing && !r.dims.storage.clearing, "{t}");
    }
}

#[test]
fn runaways_lists_every_active_rule_sorted_by_key() {
    let f = RUNAWAY_FOR.as_secs();
    let mut s = Stream::new();
    s.apps = Some(vec![
        app("com.z.z", "Zed", 503, GB, 9.5),
        app("com.docker.docker", "Docker", 500, GB, 9.0),
        app("own:yes", "yes", 501, GB, 9.9),
    ]);
    // Higher reasons rank the runaways out of `reasons`.
    s.sample.memory.pressure = PressureLevel::Critical;
    s.sample.thermal = ThermalState::Critical;
    s.sample.disk = Some(disk(5 * GB, 4 * GB));
    let r = s.run_with_snapshots(0, f + 30);
    assert!(
        !r.reasons
            .iter()
            .any(|x| matches!(x.kind, ReasonKind::CpuRunaway { .. })),
        "{:?}",
        kinds(&r)
    );
    let keys: Vec<&str> = r.runaways.iter().map(|x| x.key.as_str()).collect();
    assert_eq!(keys, ["com.docker.docker", "com.z.z", "own:yes"]);
    // The streak started at the first snapshot (t = 0).
    assert!(r.runaways.iter().all(|x| x.since_wall == WALL0));
    assert_eq!(r.runaways[2].name, "yes");
    // `forced` keeps them and resets `clearing` on the dimensions it sets.
    let mut real = r.clone();
    real.dims.memory.clearing = true;
    let forced = real.forced(Level::Strained, None);
    assert_eq!(forced.runaways, r.runaways);
    assert!(!forced.dims.memory.clearing && !forced.dims.cpu.clearing);
    let _: &[Runaway] = &forced.runaways;
}
