//! Memory on Windows (SPEC-0031 §3.3). Same functions as `memory.rs`.

use std::time::Instant;

use super::MemorySample;
use super::sysctl::CollectError;

/// Long-lived reader on the sampler thread.
pub struct MemoryReader;

impl MemoryReader {
    pub fn new() -> Result<Self, CollectError> {
        Ok(Self)
    }

    /// The next rate starts from scratch (start, wake).
    pub fn rebaseline(&mut self) {}

    /// One fast-tick read. An `Err` skips the tick: no sample, never a guess.
    // SPEC-0031 fills this.
    pub fn read(
        &mut self,
        _now: Instant,
    ) -> Result<(MemorySample, Option<CollectError>), CollectError> {
        Err(CollectError::Parse {
            what: "memory (not measured on this system yet)",
        })
    }
}
