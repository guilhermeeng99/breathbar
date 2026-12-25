//! The verdict sub-DTO (SPEC-0009 §3.1), extended by SPEC-0010 §3.2 with the
//! ranked reasons. PURE: raw numbers only; the WebView writes every sentence.

use serde::{Deserialize, Serialize};

use crate::health::{
    CauseId, Certainty, Culprit, CulpritKey, Dimension, HealthReport, Level, Reason, ReasonKind,
    Severity,
};

#[cfg(test)]
#[path = "health_tests.rs"]
mod tests;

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
    /// Engine order, ≤ 3, empty when the verdict is Ok (SPEC-0010).
    pub reasons: Vec<ReasonDto>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SeverityDto {
    Info,
    Strained,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DimensionDto {
    Memory,
    Storage,
    Thermal,
    Cpu,
    Uptime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReasonKindDto {
    MemoryPressure,
    SwapGrowth,
    Swapping,
    DiskFull,
    DiskLow,
    DiskForecast,
    Hot,
    Warm,
    LowPower,
    CpuBusy,
    CpuRunaway,
    LongUptime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CauseIdDto {
    Spotlight,
    Photos,
    #[serde(rename = "icloud")]
    ICloud,
    TimeMachine,
    MacosUpdate,
    // Windows and Linux only (SPEC-0031 §3.9).
    SearchIndex,
    Antivirus,
    SystemUpdate,
    Maintenance,
    CloudSync,
    Backup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CertaintyDto {
    Measured,
    Probable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasonDto {
    pub kind: ReasonKindDto,
    pub severity: SeverityDto,
    pub dimension: DimensionDto,
    /// `Reason.since_wall`.
    pub since_unix: u64,
    pub temporary: bool,
    /// Swap bytes, shown free bytes or whole days (`Reason.value`).
    pub value: Option<u64>,
    pub by_real_free: bool,
    /// `CpuRunaway`'s app key; `None` for every other kind.
    pub app_key: Option<String>,
    /// Engine order.
    pub culprits: Vec<CulpritDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CulpritDto {
    /// `AppUsage.key`; `None` ⇔ the "macOS (sistema)" bucket.
    pub key: Option<String>,
    /// `""` for the bucket (the UI translates `app.system`).
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_pct: f32,
    pub cause: Option<CauseDto>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CauseDto {
    pub id: CauseIdDto,
    pub certainty: CertaintyDto,
}

/// `From` for a plain enum whose DTO has the same variant names.
macro_rules! same_variants {
    ($from:ident => $to:ident { $($v:ident),+ $(,)? }) => {
        impl From<$from> for $to {
            fn from(value: $from) -> Self {
                match value {
                    $($from::$v => Self::$v,)+
                }
            }
        }
    };
}

same_variants!(Severity => SeverityDto { Info, Strained, Critical });
same_variants!(Dimension => DimensionDto { Memory, Storage, Thermal, Cpu, Uptime });
same_variants!(CauseId => CauseIdDto {
    Spotlight, Photos, ICloud, TimeMachine, MacosUpdate,
    SearchIndex, Antivirus, SystemUpdate, Maintenance, CloudSync, Backup,
});
same_variants!(Certainty => CertaintyDto { Measured, Probable });

impl From<&ReasonKind> for ReasonKindDto {
    fn from(k: &ReasonKind) -> Self {
        match k {
            ReasonKind::MemoryPressure => Self::MemoryPressure,
            ReasonKind::SwapGrowth => Self::SwapGrowth,
            ReasonKind::Swapping => Self::Swapping,
            ReasonKind::DiskFull => Self::DiskFull,
            ReasonKind::DiskLow => Self::DiskLow,
            ReasonKind::DiskForecast => Self::DiskForecast,
            ReasonKind::Hot => Self::Hot,
            ReasonKind::Warm => Self::Warm,
            ReasonKind::LowPower => Self::LowPower,
            ReasonKind::CpuBusy => Self::CpuBusy,
            ReasonKind::CpuRunaway { .. } => Self::CpuRunaway,
            ReasonKind::LongUptime => Self::LongUptime,
        }
    }
}

impl From<&Culprit> for CulpritDto {
    fn from(c: &Culprit) -> Self {
        Self {
            key: match &c.key {
                CulpritKey::App(key) => Some(key.clone()),
                CulpritKey::System => None,
            },
            name: c.name.clone(),
            memory_bytes: c.memory_bytes,
            cpu_pct: c.cpu_pct,
            cause: c.cause.map(|cause| CauseDto {
                id: cause.id.into(),
                certainty: cause.certainty.into(),
            }),
        }
    }
}

impl From<&Reason> for ReasonDto {
    fn from(r: &Reason) -> Self {
        Self {
            kind: (&r.kind).into(),
            severity: r.severity.into(),
            dimension: r.dimension.into(),
            since_unix: r.since_wall,
            temporary: r.temporary,
            value: r.value,
            by_real_free: r.by_real_free,
            app_key: match &r.kind {
                ReasonKind::CpuRunaway { key } => Some(key.clone()),
                _ => None,
            },
            culprits: r.culprits.iter().map(CulpritDto::from).collect(),
        }
    }
}

impl HealthReportDto {
    /// Pure and total. `r` is the shown report (`tray::shown_report`).
    pub fn from_report(r: &HealthReport) -> Self {
        Self {
            verdict: r.verdict.into(),
            since_unix: r.since,
            reasons: r.reasons.iter().map(ReasonDto::from).collect(),
        }
    }
}
