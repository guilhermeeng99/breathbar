//! The storage sub-DTO (SPEC-0009 §3.1). Owned by SPEC-0012, which adds
//! fields (`level`, `byRealFree`).

use serde::{Deserialize, Serialize};

use crate::health::HealthReport;
use crate::sampler::DiskSample;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageDto {
    pub capacity: u64,
    pub available: u64,
    pub real_free: u64,
    /// The gated forecast (`HealthReport.forecast`), in days.
    pub forecast_days: Option<u32>,
}

/// `None` while the sample has no disk reading yet.
pub fn build(disk: Option<&DiskSample>, report: &HealthReport) -> Option<StorageDto> {
    disk.map(|d| StorageDto {
        capacity: d.capacity,
        available: d.available,
        real_free: d.real_free,
        forecast_days: report.forecast.map(|f| f.days),
    })
}
