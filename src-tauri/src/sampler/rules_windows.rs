//! PURE rules of the Windows collectors (SPEC-0031 §3.3, §3.5). The numbers are in
//! `health::thresholds::windows`.
// SPEC-0031 fills this: `level(&Memory) -> PressureLevel` and `cpu_row(..) -> [u64; 4]`.

/// Bytes, as `GlobalMemoryStatusEx` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // SPEC-0031 fills this: `memory` uses it.
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub commit_limit: u64,
    pub commit_left: u64,
}
