//! Total CPU on Linux (SPEC-0031 §3.5). Same functions as `cpu.rs`.

use std::fs;

use super::meters::CpuMeter;
use super::rules_linux::parse_stat;
use super::sysctl::{CollectError, io};

const STAT: &str = "/proc/stat";

fn rows() -> Result<Vec<[u64; 4]>, CollectError> {
    let text = fs::read_to_string(STAT).map_err(|e| io(STAT, &e))?;
    let rows = parse_stat(&text);
    if rows.is_empty() {
        return Err(CollectError::Parse { what: STAT });
    }
    Ok(rows)
}

/// Long-lived reader: keeps the baseline and the last value.
#[derive(Default)]
pub struct CpuReader(CpuMeter);

impl CpuReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a fresh baseline (start, wake).
    pub fn rebaseline(&mut self) -> Result<(), CollectError> {
        self.0.rebaseline(rows()?);
        Ok(())
    }

    /// Total CPU since the previous read, 0..=100. Without a usable delta the
    /// previous value is kept (0.0 if there is none).
    pub fn read(&mut self) -> Result<f32, CollectError> {
        Ok(self.0.read(rows()?))
    }
}
