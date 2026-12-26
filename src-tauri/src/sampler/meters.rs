//! PURE meters of the Windows and Linux collectors (SPEC-0031 §3.3 to §3.7):
//! swap-outs that count only while memory is full, the CPU share between two
//! reads, and the end of a sleep.

use std::time::Duration;

/// Its own total of the swapped-out bytes: the growth of the system's counter
/// while the memory is full.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)] // SPEC-0031 fills this: `memory` uses it.
pub struct SwapoutMeter {
    total: u64,
}

#[allow(dead_code)] // SPEC-0031 fills this: `memory` uses it.
impl SwapoutMeter {
    /// Adds the growth of `raw` when `counts`, and returns the total. A first,
    /// missing or backward read only moves the baseline.
    // SPEC-0031 fills this.
    pub fn add(&mut self, _raw: Option<u64>, _counts: bool) -> u64 {
        self.total
    }
}

/// The CPU share between two reads, with the rules of `CpuReader`.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(dead_code)] // SPEC-0031 fills this: `cpu` uses it.
pub struct CpuMeter {
    /// Ticks of 10 ms per row: user, system, idle, nice.
    baseline: Option<Vec<[u64; 4]>>,
    last_pct: Option<f32>,
}

#[allow(dead_code)] // SPEC-0031 fills this: `cpu` uses it.
impl CpuMeter {
    pub fn rebaseline(&mut self, rows: Vec<[u64; 4]>) {
        self.baseline = Some(rows);
    }

    /// 0..=100 of all cores since the baseline; the last value (0.0 if there
    /// is none) when too little time passed.
    // SPEC-0031 fills this.
    pub fn read(&mut self, _rows: Vec<[u64; 4]>) -> f32 {
        self.last_pct.unwrap_or(0.0)
    }
}

/// Notices that the computer slept: neither system tells a program without a
/// window or a D-Bus listener.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub struct SleepWatch {
    /// What `system::time_asleep` answered last.
    asleep: Option<Duration>,
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
impl SleepWatch {
    /// True when the time asleep grew since the last call, or when the worker
    /// woke much later than it asked for (`overdue`). The first call sets the
    /// baseline.
    // SPEC-0031 fills this.
    pub fn slept(&mut self, asleep: Option<Duration>, _overdue: Duration) -> bool {
        self.asleep = asleep;
        false
    }
}
