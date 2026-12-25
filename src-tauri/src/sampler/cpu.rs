//! Total CPU from per-core tick counters (SPEC-0004 §3.5).

use mach2::kern_return::KERN_SUCCESS;
use mach2::mach_types::host_t;
use mach2::processor_info::processor_info_array_t;

use super::maths::{Ticks, long_enough, total_pct};
use super::sysctl::CollectError;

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
