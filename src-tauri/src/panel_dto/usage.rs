//! The "used / total" figure in each card's header (SPEC-0025 §3.2) and the
//! reason line under it (SPEC-0029 §3.3). PURE: raw numbers, the engine's held
//! levels and its leading reasons; the WebView formats, colours and words them.
//! Storage needs no field here: `StorageDto` already has its capacity, free
//! space and level.

use serde::{Deserialize, Serialize};

use super::health::{LevelDto, ReasonDto};
use crate::health::{HealthReport, Lead};
use crate::sampler::Sample;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// `report.leading.memory`: `Some` exactly when `memory_level` is not Ok.
    pub memory_reason: Option<ReasonDto>,
    /// The problem is over and only the exit hold keeps the level.
    pub memory_easing: bool,
    /// `report.leading.cpu`, like `memory_reason`.
    pub cpu_reason: Option<ReasonDto>,
    pub cpu_easing: bool,
}

pub fn build(sample: &Sample, report: &HealthReport) -> UsageDto {
    let total_pct = sample.cpu.total_pct;
    let reason = |lead: &Option<Lead>| lead.as_ref().map(|l| ReasonDto::from(&l.reason));
    let easing = |lead: &Option<Lead>| lead.as_ref().is_some_and(|l| l.easing);
    let leading = &report.leading;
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
        memory_reason: reason(&leading.memory),
        memory_easing: easing(&leading.memory),
        cpu_reason: reason(&leading.cpu),
        cpu_easing: easing(&leading.cpu),
    }
}
