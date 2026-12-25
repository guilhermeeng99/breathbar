//! Total CPU from per-core tick counters (SPEC-0004 §3.5).

use mach2::kern_return::KERN_SUCCESS;
use mach2::mach_types::host_t;
use mach2::processor_info::processor_info_array_t;

use super::sysctl::CollectError;

/// Per-core ticks in `libc::CPU_STATE_*` order: user, system, idle, nice.
pub type Ticks = Vec<[u32; 4]>;

/// Busy share of all cores between two readings, 0..=100. `None` when the core
/// count changed or no time passed.
pub fn total_pct(prev: &[[u32; 4]], cur: &[[u32; 4]]) -> Option<f32> {
    if prev.len() != cur.len() || cur.is_empty() {
        return None;
    }
    let (mut busy, mut total) = (0u64, 0u64);
    for (p, c) in prev.iter().zip(cur) {
        let d = |i: usize| u64::from(c[i].wrapping_sub(p[i]));
        let core_busy = d(libc::CPU_STATE_USER as usize)
            + d(libc::CPU_STATE_SYSTEM as usize)
            + d(libc::CPU_STATE_NICE as usize);
        busy += core_busy;
        total += core_busy + d(libc::CPU_STATE_IDLE as usize);
    }
    if total == 0 {
        return None;
    }
    Some((busy as f64 / total as f64 * 100.0) as f32)
}

/// Ticks per core a delta must cover before it is published (~0.5 s at the
/// 100 Hz tick rate). Event-driven reads (panel shown, power/thermal changes)
/// can come milliseconds after a grid read; such tiny windows are too coarse.
pub const MIN_TICKS_PER_CORE: u64 = 50;

/// True when the summed tick delta between two readings covers at least
/// `MIN_TICKS_PER_CORE` per core.
pub fn long_enough(prev: &[[u32; 4]], cur: &[[u32; 4]]) -> bool {
    if prev.len() != cur.len() || cur.is_empty() {
        return true; // total_pct rejects these; let it decide
    }
    let total: u64 = prev
        .iter()
        .zip(cur)
        .map(|(p, c)| {
            (0..4)
                .map(|i| u64::from(c[i].wrapping_sub(p[i])))
                .sum::<u64>()
        })
        .sum();
    total >= MIN_TICKS_PER_CORE * cur.len() as u64
}

/// Frees the array `host_processor_info` returned, also on early returns.
struct Dealloc {
    info: processor_info_array_t,
    count: u32,
}

impl Drop for Dealloc {
    fn drop(&mut self) {
        // SAFETY: `info`/`count` come from a successful host_processor_info call
        // and are freed exactly once, here; the task port is initialised by
        // libSystem before main.
        let kr = unsafe {
            mach2::vm::mach_vm_deallocate(
                mach2::traps::mach_task_self(),
                self.info as u64,
                u64::from(self.count) * std::mem::size_of::<i32>() as u64,
            )
        };
        if kr != KERN_SUCCESS {
            log::error!("sampler: mach_vm_deallocate returned {kr}");
        }
    }
}

/// Reads the per-core tick counters.
pub fn read_ticks(host: host_t) -> Result<Ticks, CollectError> {
    let mut ncpu: u32 = 0;
    let mut info: processor_info_array_t = std::ptr::null_mut();
    let mut count: u32 = 0;
    // SAFETY: all out-pointers are valid; on success the kernel hands us an
    // array of `count` integers that `Dealloc` frees.
    let kr = unsafe {
        mach2::mach_host::host_processor_info(
            host,
            libc::PROCESSOR_CPU_LOAD_INFO,
            &mut ncpu,
            &mut info,
            &mut count,
        )
    };
    if kr != KERN_SUCCESS {
        return Err(CollectError::Mach {
            call: "host_processor_info",
            kr,
        });
    }
    let guard = Dealloc { info, count };
    let per_core = libc::CPU_STATE_MAX as usize;
    if (count as usize) < ncpu as usize * per_core {
        return Err(CollectError::Unexpected {
            what: "processor info count",
            value: count.into(),
        });
    }
    // SAFETY: the kernel returned `count` ≥ ncpu × 4 initialised integers at
    // `info`, alive until `guard` drops at the end of this function.
    let raw = unsafe { std::slice::from_raw_parts(guard.info.cast::<u32>(), count as usize) };
    Ok(raw
        .chunks_exact(per_core)
        .take(ncpu as usize)
        .map(|c| [c[0], c[1], c[2], c[3]])
        .collect())
}

/// Long-lived reader: keeps the baseline and the last value.
pub struct CpuReader {
    host: host_t,
    baseline: Option<Ticks>,
    last_pct: Option<f32>,
}

impl CpuReader {
    pub fn new() -> Self {
        Self {
            // SAFETY: no preconditions; cached for the reader's lifetime.
            host: unsafe { mach2::mach_init::mach_host_self() },
            baseline: None,
            last_pct: None,
        }
    }

    /// Reads a fresh baseline (start, wake).
    pub fn rebaseline(&mut self) -> Result<(), CollectError> {
        self.baseline = Some(read_ticks(self.host)?);
        Ok(())
    }

    /// Total CPU since the previous read. Without a usable delta the previous
    /// value is kept (0.0 if there is none).
    pub fn read(&mut self) -> Result<f32, CollectError> {
        let cur = read_ticks(self.host)?;
        if self
            .baseline
            .as_deref()
            .is_some_and(|prev| !long_enough(prev, &cur))
        {
            // Keep the baseline so the next read covers a real interval.
            return Ok(self.last_pct.unwrap_or(0.0));
        }
        let pct = self
            .baseline
            .as_deref()
            .and_then(|prev| total_pct(prev, &cur));
        self.baseline = Some(cur);
        match pct {
            Some(p) => self.last_pct = Some(p),
            None => log::debug!("sampler: no CPU delta this tick, keeping the last value"),
        }
        Ok(self.last_pct.unwrap_or(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_windows_are_not_long_enough() {
        let prev = vec![[0, 0, 0, 0]; 10];
        let short = vec![[2, 1, 10, 0]; 10]; // 13 ticks per core
        let long = vec![[20, 10, 30, 0]; 10]; // 60 ticks per core
        assert!(!long_enough(&prev, &short));
        assert!(long_enough(&prev, &long));
    }

    #[test]
    fn normal() {
        let prev = [[100, 50, 800, 0], [0, 0, 0, 0]];
        let cur = [[130, 60, 850, 10], [10, 10, 80, 0]];
        // busy 30+10+10 + 10+10 = 70; idle 50 + 80 = 130
        assert_eq!(total_pct(&prev, &cur), Some(35.0));
    }

    #[test]
    fn all_idle_and_all_busy() {
        let prev = [[0, 0, 0, 0]];
        assert_eq!(total_pct(&prev, &[[0, 0, 100, 0]]), Some(0.0));
        assert_eq!(total_pct(&prev, &[[60, 30, 0, 10]]), Some(100.0));
    }

    #[test]
    fn wraps_around() {
        let prev = [[u32::MAX - 9, 0, u32::MAX - 9, 0]];
        let cur = [[10, 0, 10, 0]];
        assert_eq!(total_pct(&prev, &cur), Some(50.0));
    }

    #[test]
    fn changed_core_count_or_zero_delta() {
        let a = [[1, 1, 1, 1]];
        assert_eq!(total_pct(&a, &[[1, 1, 1, 1], [0, 0, 0, 0]]), None);
        assert_eq!(total_pct(&a, &a), None);
    }

    fn footprint() -> u64 {
        use mach2::task_info::{TASK_VM_INFO, task_vm_info};
        let mut info = task_vm_info::default();
        let mut count = (std::mem::size_of::<task_vm_info>() / std::mem::size_of::<i32>()) as u32;
        // SAFETY: `info` is a task_vm_info of `count` integers; the task port is ours.
        let kr = unsafe {
            mach2::task::task_info(
                mach2::traps::mach_task_self(),
                TASK_VM_INFO,
                (&raw mut info).cast(),
                &mut count,
            )
        };
        assert_eq!(kr, KERN_SUCCESS);
        info.phys_footprint
    }

    /// AC-3: the processor-info array is always freed. The footprint is
    /// process-wide and other tests allocate in parallel (1–2 MB in some runs),
    /// so the smallest growth of three 10 000-call batches is checked against
    /// 16 MB: a real leak (one VM page per call) grows every batch by ~160 MB.
    #[test]
    fn no_leak() {
        let mut reader = CpuReader::new();
        for _ in 0..100 {
            reader.read().unwrap();
        }
        let grown = (0..3)
            .map(|_| {
                let before = footprint();
                for _ in 0..10_000 {
                    reader.read().unwrap();
                }
                footprint().saturating_sub(before)
            })
            .min()
            .unwrap();
        assert!(grown <= 16 << 20, "footprint grew by {grown} bytes");
    }
}
