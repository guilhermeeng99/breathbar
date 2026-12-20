//! PROVISIONAL (M1 only, SPEC-0006 §3.5). **SPEC-0007 deletes this file** and
//! the tray reads `HealthReport` instead.
//!
//! One sample, no time windows, no hysteresis: the icon may flap near a
//! boundary. No swap and no CPU: both rules need windows (M2).

use crate::health::Level;
use crate::health::thresholds::{
    STORAGE_CRITICAL_AVAILABLE, STORAGE_CRITICAL_REAL_FREE, STORAGE_LOW_AVAILABLE,
};
use crate::sampler::{DiskSample, PressureLevel, Sample, ThermalState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReasonKind {
    MemoryPressure,
    DiskFull,
    DiskLow,
    Hot,
}

fn memory(s: &Sample) -> Option<(Level, ReasonKind)> {
    match s.memory.pressure {
        PressureLevel::Normal => None,
        PressureLevel::Warn => Some((Level::Strained, ReasonKind::MemoryPressure)),
        PressureLevel::Critical => Some((Level::Critical, ReasonKind::MemoryPressure)),
    }
}

fn thermal(s: &Sample) -> Option<(Level, ReasonKind)> {
    match s.thermal {
        ThermalState::Nominal | ThermalState::Fair => None,
        ThermalState::Serious => Some((Level::Strained, ReasonKind::Hot)),
        ThermalState::Critical => Some((Level::Critical, ReasonKind::Hot)),
    }
}

/// Storage on its own: `None` when `disk` is `None` or storage is OK.
pub fn provisional_storage(disk: Option<&DiskSample>) -> Option<(Level, ReasonKind)> {
    let d = disk?;
    if d.available < STORAGE_CRITICAL_AVAILABLE || d.real_free < STORAGE_CRITICAL_REAL_FREE {
        Some((Level::Critical, ReasonKind::DiskFull))
    } else if d.available < STORAGE_LOW_AVAILABLE {
        Some((Level::Strained, ReasonKind::DiskLow))
    } else {
        None
    }
}

/// Storage is Critical because of `real_free`, and `real_free` is below
/// Finder's number: the tray shows `real_free` with its own wording (§3.6).
pub fn real_free_case(disk: &DiskSample) -> bool {
    disk.real_free < STORAGE_CRITICAL_REAL_FREE && disk.real_free < disk.available
}

/// Overall level (the worst) and the winning reason. Ties go by dimension
/// priority: memory, then storage, then thermal.
pub fn provisional_level(s: &Sample) -> (Level, Option<ReasonKind>) {
    let mut best: Option<(Level, ReasonKind)> = None;
    for candidate in [memory(s), provisional_storage(s.disk.as_ref()), thermal(s)]
        .into_iter()
        .flatten()
    {
        // Strictly worse only: an equal level keeps the higher-priority reason.
        if best.is_none_or(|(level, _)| candidate.0 > level) {
            best = Some(candidate);
        }
    }
    match best {
        Some((level, reason)) => (level, Some(reason)),
        None => (Level::Ok, None),
    }
}

/// With `forced` = None: true when memory or thermal is not OK, whatever reason
/// wins. Storage alone never elevates (NFR-1). With `Some(level)`: level != Ok.
pub fn elevate_processes(s: &Sample, forced: Option<Level>) -> bool {
    match forced {
        Some(level) => level != Level::Ok,
        None => memory(s).is_some() || thermal(s).is_some(),
    }
}

/// Applies `BREATHBAR_FORCE_LEVEL` (§3.10) to the real result.
pub fn with_forced(
    real: (Level, Option<ReasonKind>),
    forced: Option<Level>,
) -> (Level, Option<ReasonKind>) {
    match forced {
        None => real,
        Some(Level::Ok) => (Level::Ok, None),
        Some(level) => (level, Some(ReasonKind::MemoryPressure)),
    }
}

#[cfg(test)]
pub mod tests {
    use std::time::Instant;

    use super::*;
    use crate::sampler::{CpuSample, MemorySample};

    pub const GB: u64 = 1_000_000_000;

    /// An all-OK sample: pressure Normal, 210 GB available, thermal Nominal.
    pub fn ok_sample() -> Sample {
        Sample {
            at: Instant::now(),
            wall: 0,
            memory: MemorySample {
                pressure: PressureLevel::Normal,
                pressure_pct: 30,
                total: 16 << 30,
                used: 8 << 30,
                app: 5 << 30,
                wired: 2 << 30,
                compressed: 1 << 30,
                cached: 3 << 30,
                swap_used: 0,
                swap_total: 0,
                swapouts_per_sec: 0.0,
                swapouts_total: 0,
            },
            cpu: CpuSample { total_pct: 12.0 },
            disk: Some(disk(210 * GB, 200 * GB)),
            thermal: ThermalState::Nominal,
            low_power: false,
            uptime_secs: 3600,
        }
    }

    pub fn disk(available: u64, real_free: u64) -> DiskSample {
        DiskSample {
            capacity: 1000 * GB,
            available,
            real_free,
        }
    }

    fn with_disk(available: u64, real_free: u64) -> Sample {
        Sample {
            disk: Some(disk(available, real_free)),
            ..ok_sample()
        }
    }

    fn with_pressure(p: PressureLevel) -> Sample {
        let mut s = ok_sample();
        s.memory.pressure = p;
        s
    }

    fn with_thermal(t: ThermalState) -> Sample {
        Sample {
            thermal: t,
            ..ok_sample()
        }
    }

    use Level::{Critical, Ok, Strained};
    use ReasonKind::{DiskFull, DiskLow, Hot, MemoryPressure};

    #[test]
    fn memory_pressure() {
        assert_eq!(provisional_level(&ok_sample()), (Ok, None));
        assert_eq!(
            provisional_level(&with_pressure(PressureLevel::Warn)),
            (Strained, Some(MemoryPressure))
        );
        assert_eq!(
            provisional_level(&with_pressure(PressureLevel::Critical)),
            (Critical, Some(MemoryPressure))
        );
    }

    #[test]
    fn swap_is_ignored() {
        let mut s = ok_sample();
        s.memory.swapouts_per_sec = 1e9;
        s.memory.swapouts_total = u64::MAX / 2;
        assert_eq!(provisional_level(&s), (Ok, None));
        assert!(!elevate_processes(&s, None));
    }

    #[test]
    fn storage_boundaries() {
        let high = STORAGE_LOW_AVAILABLE;
        let free = 100 * GB;
        assert_eq!(provisional_level(&with_disk(high, free)), (Ok, None));
        assert_eq!(
            provisional_level(&with_disk(high - 1, free)),
            (Strained, Some(DiskLow))
        );
        let crit = STORAGE_CRITICAL_AVAILABLE;
        assert_eq!(
            provisional_level(&with_disk(crit, free)),
            (Strained, Some(DiskLow))
        );
        assert_eq!(
            provisional_level(&with_disk(crit - 1, free)),
            (Critical, Some(DiskFull))
        );
        let real = STORAGE_CRITICAL_REAL_FREE;
        assert_eq!(provisional_level(&with_disk(200 * GB, real)), (Ok, None));
        assert_eq!(
            provisional_level(&with_disk(200 * GB, real - 1)),
            (Critical, Some(DiskFull))
        );
    }

    #[test]
    fn no_disk_ignores_storage() {
        let s = Sample {
            disk: None,
            ..ok_sample()
        };
        assert_eq!(provisional_storage(None), None);
        assert_eq!(provisional_level(&s), (Ok, None));
    }

    #[test]
    fn thermal_states() {
        assert_eq!(
            provisional_level(&with_thermal(ThermalState::Fair)),
            (Ok, None)
        );
        assert_eq!(
            provisional_level(&with_thermal(ThermalState::Serious)),
            (Strained, Some(Hot))
        );
        assert_eq!(
            provisional_level(&with_thermal(ThermalState::Critical)),
            (Critical, Some(Hot))
        );
    }

    #[test]
    fn ties_follow_dimension_priority() {
        let mut s = with_disk(STORAGE_CRITICAL_AVAILABLE - 1, 100 * GB);
        s.memory.pressure = PressureLevel::Critical;
        assert_eq!(provisional_level(&s), (Critical, Some(MemoryPressure)));
        let mut s = with_disk(STORAGE_LOW_AVAILABLE - 1, 100 * GB);
        s.thermal = ThermalState::Serious;
        assert_eq!(provisional_level(&s), (Strained, Some(DiskLow)));
        // A worse level wins over priority.
        s.thermal = ThermalState::Critical;
        assert_eq!(provisional_level(&s), (Critical, Some(Hot)));
    }

    #[test]
    fn storage_is_reported_even_when_memory_wins() {
        for available in [STORAGE_LOW_AVAILABLE - 1, STORAGE_CRITICAL_AVAILABLE - 1] {
            let mut s = with_disk(available, 100 * GB);
            s.memory.pressure = PressureLevel::Critical;
            assert_eq!(provisional_level(&s).1, Some(MemoryPressure));
            assert!(provisional_storage(s.disk.as_ref()).is_some());
        }
    }

    #[test]
    fn publisher_outcome_per_reason() {
        assert!(elevate_processes(&with_pressure(PressureLevel::Warn), None));
        assert!(elevate_processes(
            &with_pressure(PressureLevel::Critical),
            None
        ));
        assert!(elevate_processes(
            &with_thermal(ThermalState::Serious),
            None
        ));
        assert!(elevate_processes(
            &with_thermal(ThermalState::Critical),
            None
        ));
        assert!(!elevate_processes(
            &with_disk(STORAGE_LOW_AVAILABLE - 1, 100 * GB),
            None
        ));
        assert!(!elevate_processes(
            &with_disk(STORAGE_CRITICAL_AVAILABLE - 1, 100 * GB),
            None
        ));
        let mut s = with_disk(STORAGE_CRITICAL_AVAILABLE - 1, 100 * GB);
        s.memory.pressure = PressureLevel::Warn;
        assert_eq!(provisional_level(&s).1, Some(DiskFull));
        assert!(elevate_processes(&s, None));
        assert!(!elevate_processes(&ok_sample(), None));
        assert!(!elevate_processes(&with_thermal(ThermalState::Fair), None));
    }

    #[test]
    fn forced_levels() {
        let crit = with_pressure(PressureLevel::Critical);
        assert_eq!(
            with_forced(provisional_level(&crit), None),
            (Critical, Some(MemoryPressure))
        );
        assert_eq!(with_forced(provisional_level(&crit), Some(Ok)), (Ok, None));
        assert!(!elevate_processes(&crit, Some(Ok)));
        let ok = ok_sample();
        for level in [Strained, Critical] {
            assert_eq!(
                with_forced(provisional_level(&ok), Some(level)),
                (level, Some(MemoryPressure))
            );
            assert!(elevate_processes(&ok, Some(level)));
        }
        // The disk badge input is the real storage, untouched by the override.
        let low = with_disk(STORAGE_LOW_AVAILABLE - 1, 100 * GB);
        assert_eq!(with_forced(provisional_level(&low), Some(Ok)), (Ok, None));
        assert!(provisional_storage(low.disk.as_ref()).is_some());
    }

    #[test]
    fn real_free_case_needs_both_conditions() {
        assert!(real_free_case(&disk(400 * GB, 3 * GB)));
        assert!(!real_free_case(&disk(4 * GB, 4 * GB + GB / 2)));
        assert!(!real_free_case(&disk(400 * GB, STORAGE_CRITICAL_REAL_FREE)));
    }
}
