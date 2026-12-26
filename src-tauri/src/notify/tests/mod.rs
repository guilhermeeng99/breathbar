//! SPEC-0015 §5: policy tests over a `Script` of hand-built reports. `now =
//! base + t` (awake time), `wall = W0 + t + offset`, so monotonic and wall
//! time can diverge (sleep, restarts with a loaded ledger).

mod cap;
mod critical;
mod ledger;
mod runaway;
mod sleep;
mod storage;
mod text;
mod text_systems;

use std::time::{Duration, Instant};

use super::ledger::Ledger;
use super::policy::NotifyPolicy;
use super::{NotifyInput, Outcome, StepResult};
use crate::health::{
    DimState, Dimension, Dims, HealthReport, Level, Reason, ReasonKind, Runaway, Severity,
    StorageLevel,
};

pub const W0: u64 = 1_797_760_800;
pub const H: u64 = 3600;
pub const GB: u64 = 1_000_000_000;

fn dim<L>(level: L) -> DimState<L> {
    DimState {
        level,
        since: Instant::now(),
        since_wall: W0,
        clearing: false,
    }
}

/// An all-Ok report.
pub fn ok() -> HealthReport {
    HealthReport {
        verdict: Level::Ok,
        since: W0,
        dims: Dims {
            memory: dim(Level::Ok),
            cpu: dim(Level::Ok),
            thermal: dim(Level::Ok),
            storage: dim(StorageLevel::Ok),
        },
        reasons: Vec::new(),
        cpu_hot_apps: Vec::new(),
        forecast: None,
        runaways: Vec::new(),
        leading: Default::default(),
    }
}

/// Storage at `level` with its reason (`DiskLow`/`DiskFull`, value `free`).
pub fn storage(level: StorageLevel, free: u64) -> HealthReport {
    let mut r = ok();
    r.dims.storage.level = level;
    r.verdict = level.level();
    let kind = match level {
        StorageLevel::Ok => return r,
        StorageLevel::Low => (ReasonKind::DiskLow, Severity::Strained),
        StorageLevel::Critical => (ReasonKind::DiskFull, Severity::Critical),
    };
    let mut reason = Reason::plain(kind.0, kind.1, Dimension::Storage, W0);
    reason.value = Some(free);
    r.reasons.push(reason);
    r
}

/// Memory at `level`; `clearing` = held only by the exit hold.
pub fn memory(level: Level, clearing: bool) -> HealthReport {
    let mut r = ok();
    r.dims.memory.level = level;
    r.dims.memory.clearing = clearing;
    r.verdict = level;
    if level == Level::Critical {
        let mut reason = Reason::plain(
            ReasonKind::MemoryPressure,
            Severity::Critical,
            Dimension::Memory,
            W0,
        );
        reason.value = Some(0);
        r.reasons.push(reason);
    }
    r
}

pub fn thermal_critical() -> HealthReport {
    let mut r = ok();
    r.dims.thermal.level = Level::Critical;
    r.verdict = Level::Critical;
    r.reasons.push(Reason::plain(
        ReasonKind::Hot,
        Severity::Critical,
        Dimension::Thermal,
        W0,
    ));
    r
}

/// `keys` hot and runaway since `since_wall`.
pub fn runaways(keys: &[&str], since_wall: u64) -> HealthReport {
    let mut r = ok();
    r.cpu_hot_apps = keys.iter().map(|k| (*k).to_owned()).collect();
    r.cpu_hot_apps.sort();
    r.runaways = r
        .cpu_hot_apps
        .iter()
        .map(|k| Runaway {
            key: k.clone(),
            name: format!("name of {k}"),
            since_wall,
        })
        .collect();
    r
}

/// `keys` hot but not (yet / no longer) runaway.
pub fn hot(keys: &[&str]) -> HealthReport {
    let mut r = ok();
    r.cpu_hot_apps = keys.iter().map(|k| (*k).to_owned()).collect();
    r
}

pub struct Script {
    pub policy: NotifyPolicy,
    pub base: Instant,
    pub offset: u64,
    pub panel: bool,
    pub active: bool,
    pub enabled: bool,
    pub known: bool,
    pub muted: Vec<String>,
}

impl Script {
    pub fn new() -> Self {
        Self::with_ledger(Ledger::default())
    }

    pub fn with_ledger(ledger: Ledger) -> Self {
        Script {
            policy: NotifyPolicy::new(ledger),
            base: Instant::now(),
            offset: 0,
            panel: false,
            active: false,
            enabled: true,
            known: true,
            muted: Vec::new(),
        }
    }

    pub fn wall(&self, t: u64) -> u64 {
        W0 + t + self.offset
    }

    pub fn step(&mut self, t: u64, report: &HealthReport) -> StepResult {
        let wall = self.wall(t);
        self.policy.step(&NotifyInput {
            report,
            storage_known: self.known,
            panel_visible: self.panel,
            app_active: self.active,
            enabled: self.enabled,
            muted: &self.muted,
            now: self.base + Duration::from_secs(t),
            wall,
        })
    }

    /// The outcomes as `"deliver <event>"` / `"<reason> <event>"`.
    pub fn at(&mut self, t: u64, report: &HealthReport) -> Vec<String> {
        summary(&self.step(t, report))
    }

    /// Steps every 5 s in `from..=to`; all outcomes, in order.
    pub fn run(&mut self, from: u64, to: u64, report: &HealthReport) -> Vec<String> {
        let mut out = Vec::new();
        let mut t = from;
        while t <= to {
            out.extend(self.at(t, report));
            t += 5;
        }
        out
    }
}

pub fn summary(result: &StepResult) -> Vec<String> {
    result
        .outcomes
        .iter()
        .map(|o| match o {
            Outcome::Deliver(e) => format!("deliver {e}"),
            Outcome::Drop(e, why) => format!("{} {e}", why.name()),
        })
        .collect()
}

pub fn none() -> Vec<String> {
    Vec::new()
}

pub fn one(s: &str) -> Vec<String> {
    vec![s.to_owned()]
}
