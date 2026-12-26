//! The health engine (SPEC-0007): a PURE module that turns the stream of
//! samples and process snapshots into a `HealthReport`. It reads no clock and
//! calls no macOS API (AC-19); time comes in as arguments and sample times.

pub mod causes;
#[cfg(any(test, target_os = "linux"))]
pub mod causes_linux;
#[cfg(any(test, target_os = "windows"))]
pub mod causes_windows;
pub mod engine;
pub mod forced;
pub mod forecast;
pub mod rank;
pub mod rules;
pub mod runaway;
pub mod thresholds;
pub mod window;

#[cfg(test)]
pub mod tests;

use std::time::Instant;

use serde::Serialize;

pub use self::causes::{CauseId, Certainty, Culprit, CulpritKey};
pub use self::engine::HealthEngine;
use self::forecast::Forecast;
pub use self::rank::Reason;
/// The one real-free predicate shared by the engine, the tray and the panel
/// (SPEC-0012 §3.2).
pub use self::rules::by_real_free;

/// Ordered: `Ok < Strained < Critical`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Level {
    Ok,
    Strained,
    Critical,
}

/// Ordered: `Info < Strained < Critical`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Strained,
    Critical,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum StorageLevel {
    #[default]
    Ok,
    Low,
    Critical,
}

impl StorageLevel {
    /// For the verdict: Low → Strained, Critical → Critical.
    pub fn level(self) -> Level {
        match self {
            StorageLevel::Ok => Level::Ok,
            StorageLevel::Low => Level::Strained,
            StorageLevel::Critical => Level::Critical,
        }
    }
}

/// Declaration order = the model's dimension priority (§3.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dimension {
    Memory,
    Storage,
    Thermal,
    Cpu,
    Uptime,
}

/// Declaration order = the last ranking tie-break (§3.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReasonKind {
    MemoryPressure,
    SwapGrowth,
    Swapping,
    DiskFull,
    DiskLow,
    /// SPEC-0008: Info, never a level.
    DiskForecast,
    Hot,
    Warm,
    LowPower,
    CpuBusy,
    /// `key` = `AppUsage.key`.
    CpuRunaway {
        key: String,
    },
    LongUptime,
}

impl ReasonKind {
    /// Declaration index, for ranking.
    pub fn order(&self) -> u8 {
        match self {
            Self::MemoryPressure => 0,
            Self::SwapGrowth => 1,
            Self::Swapping => 2,
            Self::DiskFull => 3,
            Self::DiskLow => 4,
            Self::DiskForecast => 5,
            Self::Hot => 6,
            Self::Warm => 7,
            Self::LowPower => 8,
            Self::CpuBusy => 9,
            Self::CpuRunaway { .. } => 10,
            Self::LongUptime => 11,
        }
    }

    /// The variant name without payload: safe for `info!` (no app keys).
    pub fn name(&self) -> &'static str {
        match self {
            Self::MemoryPressure => "MemoryPressure",
            Self::SwapGrowth => "SwapGrowth",
            Self::Swapping => "Swapping",
            Self::DiskFull => "DiskFull",
            Self::DiskLow => "DiskLow",
            Self::DiskForecast => "DiskForecast",
            Self::Hot => "Hot",
            Self::Warm => "Warm",
            Self::LowPower => "LowPower",
            Self::CpuBusy => "CpuBusy",
            Self::CpuRunaway { .. } => "CpuRunaway",
            Self::LongUptime => "LongUptime",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DimState<L> {
    pub level: L,
    pub since: Instant,
    pub since_wall: u64,
    /// SPEC-0015 §3.2: the level is kept only by `EXIT_HOLD` (every active
    /// rule at that level is clearing). Thermal and storage: always false.
    pub clearing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dims {
    pub memory: DimState<Level>,
    pub cpu: DimState<Level>,
    pub thermal: DimState<Level>,
    pub storage: DimState<StorageLevel>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HealthReport {
    pub verdict: Level,
    /// Unix seconds of the last verdict change.
    pub since: u64,
    pub dims: Dims,
    /// Ranked, ≤ `MAX_REASONS`, empty when the verdict is Ok (§3.8).
    pub reasons: Vec<Reason>,
    /// `AppUsage` keys at ≥ `RUNAWAY_CORE_PCT`, sorted (§3.6).
    pub cpu_hot_apps: Vec<String>,
    /// The gated forecast: `None` while storage is Critical (SPEC-0008 §3.5).
    pub forecast: Option<Forecast>,
    /// Every active R6 rule, untruncated, sorted by `key` (SPEC-0015 §3.2).
    pub runaways: Vec<Runaway>,
    /// What the Memory and Processor cards say (SPEC-0029 §3.4).
    pub leading: Leading,
}

/// Per card: `Some` exactly when that dimension's level is not Ok. `reasons`
/// cannot give this, because it is cut to three across all dimensions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leading {
    pub memory: Option<Lead>,
    pub cpu: Option<Lead>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lead {
    /// A cause that still goes on comes before one kept only by its exit hold.
    pub reason: Reason,
    /// The dimension's condition has been false for `EASING_AFTER`. Not the
    /// same as `DimState.clearing`, which is also true while a cause that goes
    /// on is covering its window again.
    pub easing: bool,
}

/// One active runaway rule: `name` is the `AppUsage.name`, `since_wall` the
/// streak start (SPEC-0015 §3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runaway {
    pub key: String,
    pub name: String,
    pub since_wall: u64,
}

impl HealthReport {
    /// §3.10: the held memory, CPU or thermal level is not Ok. Storage never
    /// elevates (SPEC-0006 §3.5, SPEC-0004 rule 9).
    pub fn elevate_processes(&self) -> bool {
        [self.dims.memory, self.dims.cpu, self.dims.thermal]
            .iter()
            .any(|d| d.level != Level::Ok)
    }
}
