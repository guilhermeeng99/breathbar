//! The "used / total" figure in each card's header (SPEC-0025 §3.2). PURE:
//! raw numbers and the engine's held levels; the WebView formats and colours
//! them. Storage needs no field here: `StorageDto` already has its capacity,
//! free space and level.

use serde::{Deserialize, Serialize};

use super::health::LevelDto;
use crate::health::HealthReport;
use crate::sampler::Sample;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageDto {
    /// `MemorySample.used` (app + wired + compressed, Activity Monitor's
    /// "Memory Used"), in bytes.
    pub memory_used_bytes: u64,
    /// `MemorySample.total` (`hw.memsize`), in bytes.
    pub memory_total_bytes: u64,
    /// The engine's held memory level (`report.dims.memory`).
    pub memory_level: LevelDto,
    /// `CpuSample.total_pct`: 0..=100 of the whole Mac.
    pub cpu_pct: f32,
    /// The engine's held CPU level (`report.dims.cpu`).
    pub cpu_level: LevelDto,
}

pub fn build(sample: &Sample, report: &HealthReport) -> UsageDto {
    let total_pct = sample.cpu.total_pct;
    UsageDto {
        memory_used_bytes: sample.memory.used.min(sample.memory.total),
        memory_total_bytes: sample.memory.total,
        memory_level: report.dims.memory.level.into(),
        cpu_pct: if total_pct.is_finite() {
            total_pct.clamp(0.0, 100.0)
        } else {
            0.0
        },
        cpu_level: report.dims.cpu.level.into(),
    }
}
