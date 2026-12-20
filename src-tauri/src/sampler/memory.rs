//! Memory pressure, the memory breakdown and swap (SPEC-0004 §3.5).

use std::time::Instant;

use mach2::host_info::HOST_VM_INFO64_COUNT;
use mach2::kern_return::KERN_SUCCESS;
use mach2::mach_types::host_t;
use mach2::vm_statistics::vm_statistics64;

use super::sysctl::{self, CollectError};
use super::{MemorySample, PressureLevel};

/// The raw VM page counts the formulas need.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VmCounts {
    pub internal: u64,
    pub purgeable: u64,
    pub wire: u64,
    pub compressor: u64,
    pub external: u64,
    pub swapouts: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Breakdown {
    pub app: u64,
    pub wired: u64,
    pub compressed: u64,
    pub cached: u64,
    pub used: u64,
}

/// Everything one fast tick reads, before any maths.
#[derive(Clone, Copy, Debug)]
pub struct RawMemory {
    pub pressure_level: i32,
    pub memorystatus_level: i32,
    pub counts: VmCounts,
    pub swap_used: u64,
    pub swap_total: u64,
}

pub fn pressure_level(raw: i32) -> Result<PressureLevel, CollectError> {
    match raw {
        1 => Ok(PressureLevel::Normal),
        2 => Ok(PressureLevel::Warn),
        4 => Ok(PressureLevel::Critical),
        other => Err(CollectError::Unexpected {
            what: "memory pressure level",
            value: other.into(),
        }),
    }
}

/// Used only after `pressure_level` failed: never a silent `Normal`.
pub fn pressure_fallback(raw: i32, last: Option<PressureLevel>) -> PressureLevel {
    match raw {
        r if r > 4 => PressureLevel::Critical,
        3 => PressureLevel::Warn,
        _ => last.unwrap_or(PressureLevel::Warn),
    }
}

pub fn pressure_pct(memorystatus_level: i32) -> u8 {
    // Clamped to 0..=100 first, so the cast cannot truncate.
    (100 - memorystatus_level.clamp(0, 100)) as u8
}

pub fn breakdown(c: &VmCounts, page: u64, _total: u64) -> Breakdown {
    let app = c.internal.saturating_sub(c.purgeable).saturating_mul(page);
    let wired = c.wire.saturating_mul(page);
    let compressed = c.compressor.saturating_mul(page);
    let cached = c.external.saturating_add(c.purgeable).saturating_mul(page);
    Breakdown {
        app,
        wired,
        compressed,
        cached,
        used: app.saturating_add(wired).saturating_add(compressed),
    }
}

/// Swapped-out bytes per second between two `(time, cumulative bytes)` points.
pub fn swapout_rate(prev: Option<(Instant, u64)>, now: (Instant, u64)) -> f64 {
    let Some((t0, b0)) = prev else { return 0.0 };
    let dt = now.0.saturating_duration_since(t0).as_secs_f64();
    if dt <= 0.0 {
        return 0.0;
    }
    if now.1 < b0 {
        log::warn!(
            "sampler: swap-out counter went backwards ({b0} → {})",
            now.1
        );
        return 0.0;
    }
    (now.1 - b0) as f64 / dt
}

/// Builds a `MemorySample` from raw values. An unknown pressure value only
/// affects `pressure`; the error is returned for logging.
pub fn assemble(
    raw: &RawMemory,
    page: u64,
    total: u64,
    last_pressure: Option<PressureLevel>,
    prev_swap: Option<(Instant, u64)>,
    now: Instant,
) -> (MemorySample, Option<CollectError>) {
    let (pressure, error) = match pressure_level(raw.pressure_level) {
        Ok(level) => (level, None),
        Err(e) => (
            pressure_fallback(raw.pressure_level, last_pressure),
            Some(e),
        ),
    };
    let b = breakdown(&raw.counts, page, total);
    let swapouts_total = raw.counts.swapouts.saturating_mul(page);
    let sample = MemorySample {
        pressure,
        pressure_pct: pressure_pct(raw.memorystatus_level),
        total,
        used: b.used,
        app: b.app,
        wired: b.wired,
        compressed: b.compressed,
        cached: b.cached,
        swap_used: raw.swap_used,
        swap_total: raw.swap_total,
        swapouts_per_sec: swapout_rate(prev_swap, (now, swapouts_total)),
        swapouts_total,
    };
    (sample, error)
}

/// Long-lived reader on the sampler thread.
pub struct MemoryReader {
    host: host_t,
    page: u64,
    total: u64,
    last_pressure: Option<PressureLevel>,
    prev_swap: Option<(Instant, u64)>,
}

impl MemoryReader {
    pub fn new() -> Result<Self, CollectError> {
        // Fallible reads first: the host send right is only taken once nothing
        // can fail, so an error path never leaks a reference.
        let page = sysctl::read::<u64>(c"hw.pagesize")?;
        let total = sysctl::read::<u64>(c"hw.memsize")?;
        Ok(Self {
            // SAFETY: no preconditions; the send right is cached for the life of
            // the reader instead of taking a new reference every tick.
            host: unsafe { mach2::mach_init::mach_host_self() },
            page,
            total,
            last_pressure: None,
            prev_swap: None,
        })
    }

    /// The next rate starts from scratch (start, wake).
    pub fn rebaseline(&mut self) {
        self.prev_swap = None;
    }

    /// One fast-tick read. `Err` only for a failed syscall; an unknown pressure
    /// value comes back as the second element.
    pub fn read(
        &mut self,
        now: Instant,
    ) -> Result<(MemorySample, Option<CollectError>), CollectError> {
        let pressure_level = sysctl::read::<i32>(c"kern.memorystatus_vm_pressure_level")?;
        let memorystatus_level = sysctl::read::<i32>(c"kern.memorystatus_level")?;
        let counts = self.vm_counts()?;
        let swap = sysctl::read::<libc::xsw_usage>(c"vm.swapusage")?;
        let raw = RawMemory {
            pressure_level,
            memorystatus_level,
            counts,
            swap_used: swap.xsu_used,
            swap_total: swap.xsu_total,
        };
        let (sample, error) = assemble(
            &raw,
            self.page,
            self.total,
            self.last_pressure,
            self.prev_swap,
            now,
        );
        self.last_pressure = Some(sample.pressure);
        self.prev_swap = Some((now, sample.swapouts_total));
        Ok((sample, error))
    }

    fn vm_counts(&self) -> Result<VmCounts, CollectError> {
        let mut stats = vm_statistics64::default();
        let mut count = HOST_VM_INFO64_COUNT;
        // SAFETY: `stats` is a vm_statistics64 of HOST_VM_INFO64_COUNT integers,
        // which is what `count` tells the kernel it may write.
        let kr = unsafe {
            mach2::mach_host::host_statistics64(
                self.host,
                libc::HOST_VM_INFO64,
                (&raw mut stats).cast(),
                &mut count,
            )
        };
        if kr != KERN_SUCCESS {
            return Err(CollectError::Mach {
                call: "host_statistics64",
                kr,
            });
        }
        Ok(VmCounts {
            internal: stats.internal_page_count.into(),
            purgeable: stats.purgeable_count.into(),
            wire: stats.wire_count.into(),
            compressor: stats.compressor_page_count.into(),
            external: stats.external_page_count.into(),
            swapouts: stats.swapouts,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn pressure_levels() {
        assert_eq!(pressure_level(1).unwrap(), PressureLevel::Normal);
        assert_eq!(pressure_level(2).unwrap(), PressureLevel::Warn);
        assert_eq!(pressure_level(4).unwrap(), PressureLevel::Critical);
        for bad in [0, 3, 5] {
            assert!(pressure_level(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn pressure_fallbacks() {
        assert_eq!(pressure_fallback(5, None), PressureLevel::Critical);
        assert_eq!(pressure_fallback(3, None), PressureLevel::Warn);
        assert_eq!(
            pressure_fallback(0, Some(PressureLevel::Normal)),
            PressureLevel::Normal
        );
        assert_eq!(pressure_fallback(0, None), PressureLevel::Warn);
    }

    #[test]
    fn pressure_percent() {
        assert_eq!(pressure_pct(77), 23);
        assert_eq!(pressure_pct(0), 100);
        assert_eq!(pressure_pct(100), 0);
        assert_eq!(pressure_pct(120), 0);
        assert_eq!(pressure_pct(-5), 100);
    }

    #[test]
    fn breakdown_formulas() {
        let c = VmCounts {
            internal: 285_029,
            purgeable: 18_828,
            wire: 142_751,
            compressor: 73_499,
            external: 100_000,
            swapouts: 0,
        };
        let b = breakdown(&c, 16384, 17_179_869_184);
        assert_eq!(b.app, (285_029 - 18_828) * 16384);
        assert_eq!(b.wired, 142_751 * 16384);
        assert_eq!(b.compressed, 73_499 * 16384);
        assert_eq!(b.cached, (100_000 + 18_828) * 16384);
        assert_eq!(b.used, b.app + b.wired + b.compressed);
    }

    #[test]
    fn purgeable_above_internal_gives_zero_app() {
        let c = VmCounts {
            internal: 10,
            purgeable: 20,
            ..VmCounts::default()
        };
        assert_eq!(breakdown(&c, 16384, 0).app, 0);
    }

    #[test]
    fn swapout_rates() {
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_secs(2);
        assert_eq!(swapout_rate(None, (t1, 100)), 0.0);
        assert_eq!(swapout_rate(Some((t0, 1000)), (t1, 5000)), 2000.0);
        assert_eq!(swapout_rate(Some((t1, 1000)), (t1, 5000)), 0.0, "dt = 0");
        assert_eq!(swapout_rate(Some((t0, 5000)), (t1, 1000)), 0.0, "backwards");
    }

    #[test]
    fn unknown_pressure_still_builds_a_sample() {
        let raw = RawMemory {
            pressure_level: 0,
            memorystatus_level: 77,
            counts: VmCounts {
                internal: 100,
                wire: 50,
                compressor: 25,
                swapouts: 3,
                ..VmCounts::default()
            },
            swap_used: 1,
            swap_total: 2,
        };
        let now = Instant::now();
        let (s, err) = assemble(&raw, 16384, 1 << 34, None, None, now);
        assert_eq!(s.pressure, PressureLevel::Warn);
        assert!(matches!(
            err,
            Some(CollectError::Unexpected { value: 0, .. })
        ));
        assert_eq!(s.pressure_pct, 23);
        assert_eq!(s.used, (100 + 50 + 25) * 16384);
        assert_eq!(s.swap_used, 1);
        assert_eq!(s.swap_total, 2);
        assert_eq!(s.swapouts_total, 3 * 16384);
        assert_eq!(s.swapouts_per_sec, 0.0);
    }
}
