//! Total CPU on Windows (SPEC-0031 §3.5). Same functions as `cpu.rs`.

use super::sysctl::CollectError;

const NOT_YET: CollectError = CollectError::Parse {
    what: "cpu (not measured on this system yet)",
};

/// Long-lived reader: keeps the baseline and the last value.
pub struct CpuReader;

impl CpuReader {
    pub fn new() -> Self {
        Self
    }

    /// Reads a fresh baseline (start, wake).
    // SPEC-0031 fills this.
    pub fn rebaseline(&mut self) -> Result<(), CollectError> {
        Err(NOT_YET)
    }

    /// Total CPU since the previous read, 0..=100.
    // SPEC-0031 fills this.
    pub fn read(&mut self) -> Result<f32, CollectError> {
        Err(NOT_YET)
    }
}
