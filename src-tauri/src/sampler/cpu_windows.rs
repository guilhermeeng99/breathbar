//! Total CPU on Windows (SPEC-0031 §3.5). Same functions as `cpu.rs`.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::GetSystemTimes;

use super::meters::CpuMeter;
use super::rules_windows::cpu_row;
use super::sysctl::{CollectError, os};

/// The times are sums over the processors, so all of them are one row.
fn row(processors: u64) -> Result<[u64; 4], CollectError> {
    let (mut idle, mut kernel, mut user) = Default::default();
    // SAFETY: three valid out-pointers that live through the call.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }
        .map_err(|e| os("GetSystemTimes", &e))?;
    let units = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    Ok(cpu_row(units(idle), units(kernel), units(user), processors))
}

/// Long-lived reader: keeps the baseline and the last value.
pub struct CpuReader {
    processors: u64,
    meter: CpuMeter,
}

impl CpuReader {
    pub fn new() -> Self {
        Self {
            // Only scales the shortest interval that counts, never the share.
            processors: std::thread::available_parallelism().map_or(1, |n| n.get() as u64),
            meter: CpuMeter::default(),
        }
    }

    /// Reads a fresh baseline (start, wake).
    pub fn rebaseline(&mut self) -> Result<(), CollectError> {
        self.meter.rebaseline(vec![row(self.processors)?]);
        Ok(())
    }

    /// Total CPU since the previous read, 0..=100. Without a usable delta the
    /// previous value is kept (0.0 if there is none).
    pub fn read(&mut self) -> Result<f32, CollectError> {
        Ok(self.meter.read(vec![row(self.processors)?]))
    }
}
