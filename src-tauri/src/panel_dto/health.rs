//! The verdict sub-DTO (SPEC-0009 §3.1). Owned by SPEC-0010, which adds
//! fields (reasons, causes) additively.

use serde::{Deserialize, Serialize};

use crate::health::{HealthReport, Level};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelDto {
    Ok,
    Strained,
    Critical,
}

impl From<Level> for LevelDto {
    fn from(level: Level) -> Self {
        match level {
            Level::Ok => Self::Ok,
            Level::Strained => Self::Strained,
            Level::Critical => Self::Critical,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthReportDto {
    pub verdict: LevelDto,
    /// Unix seconds of the last verdict change.
    pub since_unix: u64,
}

/// `report` is the shown report (`tray::shown_report`).
pub fn build(report: &HealthReport) -> HealthReportDto {
    HealthReportDto {
        verdict: report.verdict.into(),
        since_unix: report.since,
    }
}
