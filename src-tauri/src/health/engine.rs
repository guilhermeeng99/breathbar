//! PURE orchestration (SPEC-0007 §3.4): `HealthEngine::step` turns one sample
//! (and the latest snapshot) into a `HealthReport`. Reads no clock.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::forecast::Forecast;
use super::rank::rank;
use super::rules::{Eval, RuleState, storage_next};
use super::runaway::Runaway;
use super::thresholds::{
    CPU_BUSY_FOR, CPU_BUSY_PCT, EXIT_HOLD, MAX_SAMPLE_GAP, MEM_CRITICAL_FOR, MEM_WARN_FOR,
    SWAP_GROWTH_BYTES, SWAP_GROWTH_MIN_PRESSURE_PCT, SWAPOUT_CRITICAL_WARN_FOR,
    SWAPOUT_HEAVY_BYTES, SWAPOUT_WINDOW, UPTIME_HINT_SECS,
};
use super::window::{MemPoint, MemRing, Sustained};
use super::{
    Dimension, Dims, HealthReport, Level, Reason, ReasonKind, Runaway as RunawayApp, Severity,
    StorageLevel,
};
use crate::processes::ProcessSnapshot;
use crate::sampler::{PressureLevel, Sample, ThermalState};

/// `wall − (now − t)` for `t ≤ now`, else `wall + (t − now)`, saturating.
pub fn wall_of(now: Instant, wall: u64, t: Instant) -> u64 {
    if t <= now {
        wall.saturating_sub(now.duration_since(t).as_secs())
    } else {
        wall.saturating_add(t.duration_since(now).as_secs())
    }
}

/// The start of a stateless condition (R7–R9, R11) and its display time,
/// written once on entry (§3.4: display times change only with the state).
fn track(
    start: &mut Option<(Instant, u64)>,
    holds: bool,
    at: Instant,
    wall_of: &impl Fn(Instant) -> u64,
) {
    if !holds {
        *start = None;
    } else if start.is_none() {
        *start = Some((at, wall_of(at)));
    }
}

#[derive(Default)]
pub struct HealthEngine {
    ring: MemRing,
    ring_full_logged: bool,
    mem_warn: Sustained,
    mem_critical: Sustained,
    cpu_busy: Sustained,
    /// Streaks of the memory and CPU conditions being false (SPEC-0029 §3.4).
    memory_quiet: Sustained,
    cpu_quiet: Sustained,
    last_at: Option<Instant>,
    epoch: Option<u32>,
    runaway: Runaway,
    /// `present_system` pids of the first snapshot (D1).
    baseline: Option<HashSet<i32>>,
    r1: RuleState,
    r2: RuleState,
    r3: RuleState,
    r4: RuleState,
    /// R4 while macOS reports pressure (SPEC-0029 §3.2).
    r4c: RuleState,
    r5: RuleState,
    storage: StorageLevel,
    hot_start: Option<(Instant, u64)>,
    warm_start: Option<(Instant, u64)>,
    low_power_start: Option<(Instant, u64)>,
    uptime_start: Option<(Instant, u64)>,
    dims: Option<Dims>,
    verdict: Option<(Level, u64)>,
    forecast_since: Option<u64>,
}

impl HealthEngine {
    pub fn new() -> Self {
        Self::default()
    }

    fn reset_fast(&mut self) {
        self.ring.clear();
        self.mem_warn.reset();
        self.mem_critical.reset();
        self.cpu_busy.reset();
        self.memory_quiet.reset();
        self.cpu_quiet.reset();
    }

    /// One evaluation (§3.4). `forecast`: SPEC-0008's result for this tick.
    /// `now` and `wall` are read together by the caller.
    pub fn step(
        &mut self,
        sample: &Sample,
        processes: Option<&ProcessSnapshot>,
        forecast: Option<&Forecast>,
        now: Instant,
        wall: u64,
    ) -> HealthReport {
        let wall_of = |t: Instant| wall_of(now, wall, t);
        // 1. Epoch (wake).
        let mut reset = false;
        if self.epoch.is_some_and(|e| e != sample.epoch) {
            self.reset_fast();
            self.runaway.reset();
            reset = true;
            log::info!("health: windows reset (epoch {})", sample.epoch);
        }
        self.epoch = Some(sample.epoch);
        // 2. Fast data; a republish (same `at`) moves nothing (AC-10).
        if self.last_at.is_none_or(|l| sample.at > l) {
            if let Some(gap) = self.last_at.map(|l| sample.at.duration_since(l))
                && gap > MAX_SAMPLE_GAP
                && !reset
            {
                self.reset_fast();
                log::info!("health: windows reset (gap fast {}s)", gap.as_secs());
            }
            let m = &sample.memory;
            let full = self.ring.push(MemPoint {
                at: sample.at,
                swap_used: m.swap_used,
                swapouts_total: m.swapouts_total,
            });
            if full && !self.ring_full_logged {
                log::warn!("health: memory ring full, oldest point dropped");
                self.ring_full_logged = true;
            }
            let at = sample.at;
            self.mem_warn
                .update(at, m.pressure != PressureLevel::Normal, MAX_SAMPLE_GAP);
            self.mem_critical
                .update(at, m.pressure == PressureLevel::Critical, MAX_SAMPLE_GAP);
            self.cpu_busy
                .update(at, sample.cpu.total_pct >= CPU_BUSY_PCT, MAX_SAMPLE_GAP);
            self.runaway
                .add_front(&sample.front_pids, sample.front_known);
            self.last_at = Some(at);
        }
        // 3. Process data.
        if let Some(p) = processes.filter(|p| self.runaway.is_new(p)) {
            if self.baseline.is_none() {
                self.baseline = Some(p.present_system.iter().map(|(pid, _)| *pid).collect());
            }
            if let Some(gap) = self.runaway.observe(p) {
                log::info!("health: windows reset (gap snapshot {}s)", gap.as_secs());
            }
        }
        // 4. Rules.
        self.update_rules(sample, now, &wall_of);
        self.storage = storage_next(self.storage, sample.disk.as_ref());
        let storage = if sample.disk.is_some() {
            self.storage
        } else {
            StorageLevel::Ok
        };
        // SPEC-0008's Critical gate, on every step.
        let forecast = forecast
            .copied()
            .filter(|_| storage != StorageLevel::Critical);
        self.forecast_since = match (forecast, self.forecast_since) {
            (None, _) => None,
            (Some(_), Some(s)) => Some(s),
            (Some(_), None) => Some(wall),
        };
        let at = sample.at;
        track(
            &mut self.hot_start,
            matches!(
                sample.thermal,
                ThermalState::Serious | ThermalState::Critical
            ),
            at,
            &wall_of,
        );
        track(
            &mut self.warm_start,
            sample.thermal == ThermalState::Fair,
            at,
            &wall_of,
        );
        track(&mut self.low_power_start, sample.low_power, at, &wall_of);
        track(
            &mut self.uptime_start,
            sample.uptime_secs > UPTIME_HINT_SECS,
            at,
            &wall_of,
        );
        // 5. Dimensions.
        let dims = self.update_dims(sample, storage, now, wall);
        // 6. Reasons.
        let mut reasons = self.reasons(sample, processes, &dims, forecast);
        // 7. Verdict.
        let verdict = [
            dims.memory.level,
            dims.cpu.level,
            dims.thermal.level,
            storage.level(),
        ]
        .into_iter()
        .max()
        .unwrap_or(Level::Ok);
        if verdict != Level::Ok
            && let Some((_, since_wall)) = self.uptime_start
        {
            let mut r = Reason::plain(
                ReasonKind::LongUptime,
                Severity::Info,
                Dimension::Uptime,
                since_wall,
            );
            r.value = Some(sample.uptime_secs / 86_400);
            reasons.push(r);
        }
        let leading = self.leading(&dims, &reasons);
        let reasons = rank(reasons, verdict, |r| self.kept_by_hold(r));
        let since = match self.verdict {
            Some((old, since)) if old == verdict => since,
            old => {
                let old = old.map_or("none".to_owned(), |(l, _)| format!("{l:?}"));
                let top = reasons.first().map_or("none", |r| r.kind.name());
                log::info!("health: verdict {old} → {verdict:?} (top={top})");
                wall
            }
        };
        self.verdict = Some((verdict, since));
        let mut runaways: Vec<RunawayApp> = self
            .runaway
            .active()
            .map(|(key, since_wall, culprit)| RunawayApp {
                key: key.to_owned(),
                name: culprit.name.clone(),
                since_wall,
            })
            .collect();
        runaways.sort_by(|a, b| a.key.cmp(&b.key));
        HealthReport {
            verdict,
            since,
            dims,
            reasons,
            cpu_hot_apps: self.runaway.hot_apps().to_vec(),
            forecast,
            runaways,
            leading,
        }
    }

    fn update_rules(&mut self, sample: &Sample, now: Instant, wall_of: &impl Fn(Instant) -> u64) {
        let streak = |s: &Sustained, n: Duration| match (s.held(), s.start()) {
            (Some(held), Some(start)) if held >= n => Eval::Holds { cond_start: start },
            _ => Eval::Clear,
        };
        let at = sample.at;
        let r3 = if sample.memory.pressure_pct < SWAP_GROWTH_MIN_PRESSURE_PCT {
            Eval::Clear
        } else {
            match self.ring.swap_growth() {
                None => Eval::Unknown,
                Some(g) if g > SWAP_GROWTH_BYTES => Eval::Holds { cond_start: at },
                Some(_) => Eval::Clear,
            }
        };
        let holds_now = |holds: bool| match holds {
            true => Eval::Holds { cond_start: at },
            false => Eval::Clear,
        };
        let swapping = self.ring.swapouts_delta() > SWAPOUT_HEAVY_BYTES;
        let warned = self
            .mem_warn
            .held()
            .is_some_and(|h| h >= SWAPOUT_CRITICAL_WARN_FOR);
        let evals = [
            streak(&self.mem_warn, MEM_WARN_FOR),
            streak(&self.mem_critical, MEM_CRITICAL_FOR),
            r3,
            holds_now(swapping),
            holds_now(swapping && warned),
            streak(&self.cpu_busy, CPU_BUSY_FOR),
        ];
        let rules = [
            &mut self.r1,
            &mut self.r2,
            &mut self.r3,
            &mut self.r4,
            &mut self.r4c,
            &mut self.r5,
        ];
        for (rule, eval) in rules.into_iter().zip(evals) {
            rule.update(eval, now, wall_of, EXIT_HOLD);
        }
        for (on, name) in self.runaway.update_rules(now, wall_of) {
            log::debug!("health: runaway {} {name}", if on { "on" } else { "off" });
        }
        // SPEC-0029 §3.4. After a reset the swap windows are empty: until they
        // are covered again, an active swap rule counts as still going on.
        let swap_goes_on = swapping
            || (self.r4.is_active() && !self.ring.covers(SWAPOUT_WINDOW))
            || matches!(r3, Eval::Holds { .. })
            || (r3 == Eval::Unknown && self.r3.is_active());
        let memory_quiet = sample.memory.pressure == PressureLevel::Normal && !swap_goes_on;
        self.memory_quiet.update(at, memory_quiet, MAX_SAMPLE_GAP);
        let cpu_quiet = sample.cpu.total_pct < CPU_BUSY_PCT && !self.runaway.hot_background();
        self.cpu_quiet.update(at, cpu_quiet, MAX_SAMPLE_GAP);
    }
}

#[path = "engine_parts.rs"]
mod parts;
#[cfg(test)]
pub(super) use parts::memory_values;

/// The debug `step` line (§3.11). `took` is measured by the publisher.
pub fn log_step(r: &HealthReport, took: Duration) {
    if !log::log_enabled!(log::Level::Debug) {
        return;
    }
    let kinds: Vec<&str> = r.reasons.iter().map(|x| x.kind.name()).collect();
    log::debug!(
        "health: step verdict={:?} memory={:?} cpu={:?} thermal={:?} storage={:?} reasons=[{}] hot={} took={}us",
        r.verdict,
        r.dims.memory.level,
        r.dims.cpu.level,
        r.dims.thermal.level,
        r.dims.storage.level,
        kinds.join(","),
        r.cpu_hot_apps.len(),
        took.as_micros()
    );
}
