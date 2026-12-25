//! `HealthEngine` steps 5 and 6 (SPEC-0007 §3.4): dimension levels and the
//! per-rule reasons. A child of `engine`, so it reads the engine's state.

use std::time::Instant;

use super::HealthEngine;
use crate::health::causes::{cpu_culprits, memory_culprits};
use crate::health::forecast::Forecast;
use crate::health::rank::compare;
use crate::health::rules::{RuleState, by_real_free, shown_free};
use crate::health::thresholds::{EASING_AFTER, SWAPOUT_WINDOW};
use crate::health::window::Sustained;
use crate::health::{
    DimState, Dimension, Dims, Lead, Leading, Level, Reason, ReasonKind, Severity, StorageLevel,
};
use crate::processes::ProcessSnapshot;
use crate::sampler::{PressureLevel, Sample, ThermalState};

/// What the memory rules saw, for the log line of a level change (SPEC-0029
/// §3.5). Numbers only; `level` is the kernel's own number.
pub(in crate::health) fn memory_values(sample: &Sample, swapouts: u64) -> String {
    let m = &sample.memory;
    let level = match m.pressure {
        PressureLevel::Normal => 1,
        PressureLevel::Warn => 2,
        PressureLevel::Critical => 4,
    };
    format!(
        "level={level} pct={} swapout={}MB/{}s swap={:.1}GB",
        m.pressure_pct,
        swapouts / 1_000_000,
        SWAPOUT_WINDOW.as_secs(),
        m.swap_used as f64 / 1e9
    )
}

impl HealthEngine {
    pub(super) fn update_dims(
        &mut self,
        sample: &Sample,
        storage: StorageLevel,
        now: Instant,
        wall: u64,
    ) -> Dims {
        let sev = |active: bool, s: Level| if active { s } else { Level::Ok };
        let memory = [
            sev(self.r1.is_active(), Level::Strained),
            sev(self.r2.is_active(), Level::Critical),
            sev(self.r3.is_active(), Level::Strained),
            sev(self.r4.is_active(), Level::Strained),
            sev(self.r4c.is_active(), Level::Critical),
        ]
        .into_iter()
        .max()
        .unwrap_or(Level::Ok);
        let cpu = sev(
            self.r5.is_active() || self.runaway.any_active(),
            Level::Strained,
        );
        let thermal = match sample.thermal {
            ThermalState::Nominal | ThermalState::Fair => Level::Ok,
            ThermalState::Serious => Level::Strained,
            ThermalState::Critical => Level::Critical,
        };
        let ok = DimState {
            level: Level::Ok,
            since: now,
            since_wall: wall,
            clearing: false,
        };
        let mut dims = self.dims.unwrap_or(Dims {
            memory: ok,
            cpu: ok,
            thermal: ok,
            storage: DimState {
                level: StorageLevel::Ok,
                since: now,
                since_wall: wall,
                clearing: false,
            },
        });
        fn set<L: Copy + PartialEq + std::fmt::Debug>(
            d: &mut DimState<L>,
            name: &str,
            level: L,
            now: Instant,
            wall: u64,
            values: impl Fn() -> String,
        ) {
            if d.level != level {
                log::info!("health: {name} {:?} → {level:?}{}", d.level, values());
                *d = DimState {
                    level,
                    since: now,
                    since_wall: wall,
                    clearing: false,
                };
            }
        }
        let seen = || format!(" ({})", memory_values(sample, self.ring.swapouts_delta()));
        set(&mut dims.memory, "memory", memory, now, wall, seen);
        set(&mut dims.cpu, "cpu", cpu, now, wall, String::new);
        set(
            &mut dims.thermal,
            "thermal",
            thermal,
            now,
            wall,
            String::new,
        );
        set(
            &mut dims.storage,
            "storage",
            storage,
            now,
            wall,
            String::new,
        );
        // SPEC-0015 §3.2: the level is kept only by the exit hold.
        let held = |rules: &[&RuleState]| {
            let mut active = rules.iter().filter(|r| r.is_active()).peekable();
            active.peek().is_some() && active.all(|r| r.clearing())
        };
        dims.memory.clearing = match memory {
            Level::Ok => false,
            Level::Strained => held(&[&self.r1, &self.r3, &self.r4]),
            Level::Critical => held(&[&self.r2, &self.r4c]),
        };
        dims.cpu.clearing = cpu != Level::Ok
            && (!self.r5.is_active() || self.r5.clearing())
            && self.runaway.all_clearing();
        self.dims = Some(dims);
        dims
    }

    /// One reason per active rule (§3.5), before ranking; uptime comes later.
    pub(super) fn reasons(
        &self,
        sample: &Sample,
        processes: Option<&ProcessSnapshot>,
        dims: &Dims,
        forecast: Option<Forecast>,
    ) -> Vec<Reason> {
        let mut out = Vec::new();
        let total = sample.cpu.total_pct;
        let base = self.baseline.as_ref();
        let swap = Some(sample.memory.swap_used);
        let memory_rules = [
            (
                self.r2
                    .since()
                    .or(self.r1.since())
                    .map(|s| (s, self.r2.is_active())),
                ReasonKind::MemoryPressure,
            ),
            (self.r3.since().map(|s| (s, false)), ReasonKind::SwapGrowth),
            (
                self.r4c
                    .since()
                    .or(self.r4.since())
                    .map(|s| (s, self.r4c.is_active())),
                ReasonKind::Swapping,
            ),
        ];
        let mut mem_culprits = None;
        for (active, kind) in memory_rules {
            let Some(((_, since_wall), critical)) = active else {
                continue;
            };
            let severity = if critical {
                Severity::Critical
            } else {
                Severity::Strained
            };
            let culprits = mem_culprits
                .get_or_insert_with(|| {
                    processes
                        .map(|p| memory_culprits(p, total, base))
                        .unwrap_or_default()
                })
                .clone();
            let mut r = Reason::plain(kind, severity, Dimension::Memory, since_wall)
                .with_culprits(culprits);
            r.value = swap;
            out.push(r);
        }
        if let Some((_, since_wall)) = self.r5.since() {
            let culprits = processes
                .map(|p| cpu_culprits(p, total, base))
                .unwrap_or_default();
            out.push(
                Reason::plain(
                    ReasonKind::CpuBusy,
                    Severity::Strained,
                    Dimension::Cpu,
                    since_wall,
                )
                .with_culprits(culprits),
            );
        }
        for (key, since_wall, culprit) in self.runaway.active() {
            let kind = ReasonKind::CpuRunaway {
                key: key.to_owned(),
            };
            out.push(
                Reason::plain(kind, Severity::Strained, Dimension::Cpu, since_wall)
                    .with_culprits(vec![culprit.clone()]),
            );
        }
        if let Some((_, since_wall)) = self.hot_start {
            let severity = if sample.thermal == ThermalState::Critical {
                Severity::Critical
            } else {
                Severity::Strained
            };
            out.push(Reason::plain(
                ReasonKind::Hot,
                severity,
                Dimension::Thermal,
                since_wall,
            ));
        }
        if let Some((_, since_wall)) = self.warm_start {
            out.push(Reason::plain(
                ReasonKind::Warm,
                Severity::Info,
                Dimension::Thermal,
                since_wall,
            ));
        }
        if let Some((_, since_wall)) = self.low_power_start {
            out.push(Reason::plain(
                ReasonKind::LowPower,
                Severity::Info,
                Dimension::Thermal,
                since_wall,
            ));
        }
        if let Some(d) = sample.disk.as_ref() {
            let storage = dims.storage;
            let kind = match storage.level {
                StorageLevel::Ok => None,
                StorageLevel::Low => Some((ReasonKind::DiskLow, Severity::Strained)),
                StorageLevel::Critical => Some((ReasonKind::DiskFull, Severity::Critical)),
            };
            if let Some((kind, severity)) = kind {
                let mut r = Reason::plain(kind, severity, Dimension::Storage, storage.since_wall);
                r.value = Some(shown_free(storage.level, d));
                r.by_real_free = by_real_free(storage.level, d);
                out.push(r);
            }
        }
        if let (Some(f), Some(since)) = (forecast, self.forecast_since) {
            let mut r = Reason::plain(
                ReasonKind::DiskForecast,
                Severity::Info,
                Dimension::Storage,
                since,
            );
            r.value = Some(u64::from(f.days));
            out.push(r);
        }
        out
    }

    /// The Memory and Processor cards' reasons (SPEC-0029 §3.4). `reasons`:
    /// every active rule's, before `rank` cuts the list. The order is `rank`'s,
    /// so a card and the tooltip never name different causes.
    pub(super) fn leading(&self, dims: &Dims, reasons: &[Reason]) -> Leading {
        let lead = |dimension: Dimension, level: Level, quiet: &Sustained| {
            let severity = match level {
                Level::Ok => return None,
                Level::Strained => Severity::Strained,
                Level::Critical => Severity::Critical,
            };
            let reason = reasons
                .iter()
                .filter(|r| r.dimension == dimension && r.severity == severity)
                .min_by(|a, b| compare(a, b, |r| self.kept_by_hold(r)))?;
            Some(Lead {
                reason: reason.clone(),
                easing: quiet.held().is_some_and(|h| h >= EASING_AFTER),
            })
        };
        Leading {
            memory: lead(Dimension::Memory, dims.memory.level, &self.memory_quiet),
            cpu: lead(Dimension::Cpu, dims.cpu.level, &self.cpu_quiet),
        }
    }

    /// The rule that gives `r` its severity is active only by its exit hold.
    /// Swap growth that goes on is the same cause as a burst of swap-outs:
    /// without that arm the two take turns as the first reason, up to 36 times
    /// an hour. Pressure reported by macOS is another cause.
    pub(super) fn kept_by_hold(&self, r: &Reason) -> bool {
        let live = |rule: &RuleState| rule.is_active() && !rule.clearing();
        let rule = match (&r.kind, r.severity) {
            (ReasonKind::MemoryPressure, Severity::Critical) => &self.r2,
            (ReasonKind::MemoryPressure, _) => &self.r1,
            (ReasonKind::SwapGrowth, _) => &self.r3,
            (ReasonKind::Swapping, Severity::Critical) => &self.r4c,
            (ReasonKind::Swapping, _) if live(&self.r3) && !live(&self.r1) => return false,
            (ReasonKind::Swapping, _) => &self.r4,
            (ReasonKind::CpuBusy, _) => &self.r5,
            (ReasonKind::CpuRunaway { key }, _) => return self.runaway.clearing(key),
            _ => return false,
        };
        rule.clearing()
    }
}
