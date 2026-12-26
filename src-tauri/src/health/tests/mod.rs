//! SPEC-0007 §4: table-driven tests over a `StreamBuilder` of synthetic
//! samples at 5 s steps from a fixed `Instant`. Boundaries come from
//! `thresholds::*` ± 1 unit, never literals. The only `Instant::now()` under
//! `health/` is the builder's base (§3.1).

mod causes_rank;
mod cpu;
mod easing;
mod hysteresis;
#[cfg(target_os = "linux")]
mod linux_bands;
#[cfg(target_os = "macos")]
mod live;
mod memory;
mod memory_level;
mod notify_fields;
mod report;
mod thermal_storage;

use std::time::{Duration, Instant};

use super::causes::{CauseId, Entry};
use super::forecast::Forecast;
use super::{Dimension, HealthEngine, HealthReport, Level, ReasonKind, Severity};
use crate::processes::{AppUsage, ProcUsage, ProcessSnapshot};
use crate::sampler::{CpuSample, DiskSample, MemorySample, PressureLevel, Sample, ThermalState};

pub const GB: u64 = 1_000 * 1_000 * 1_000;
pub const WALL0: u64 = 1_797_757_200;

/// An all-OK sample: pressure Normal, 210 GB available, thermal Nominal.
pub fn ok_sample() -> Sample {
    Sample {
        at: Instant::now(),
        wall: WALL0,
        memory: MemorySample {
            pressure: PressureLevel::Normal,
            pressure_pct: 30,
            total: 16 << 30,
            used: 8 << 30,
            app: 5 << 30,
            wired: 2 << 30,
            compressed: 1 << 30,
            cached: 3 << 30,
            swap_used: 0,
            swap_total: 0,
            swapouts_per_sec: 0.0,
            swapouts_total: 0,
        },
        cpu: CpuSample { total_pct: 12.0 },
        disk: Some(disk(210 * GB, 200 * GB)),
        thermal: ThermalState::Nominal,
        low_power: false,
        uptime_secs: 3600,
        epoch: 0,
        front_pids: Vec::new(),
        front_known: true,
    }
}

pub fn disk(available: u64, real_free: u64) -> DiskSample {
    DiskSample {
        capacity: 1000 * GB,
        available,
        real_free,
    }
}

pub fn app(key: &str, name: &str, pid: i32, memory_bytes: u64, cpu_pct: f32) -> AppUsage {
    AppUsage {
        key: key.into(),
        name: name.into(),
        bundle_id: key
            .contains('.')
            .then(|| key.to_owned())
            .filter(|k| !k.contains(':')),
        bundle_path: None,
        pids: vec![pid],
        memory_bytes,
        cpu_pct,
        own_row: key.starts_with("own:"),
        processes: vec![ProcUsage {
            pid,
            name: name.into(),
            memory_bytes,
            cpu_pct,
            start_secs: 1,
            via_host: false,
            ppid: Some(1),
            main_exe: false,
        }],
    }
}

pub fn snapshot(at: Instant, apps: Vec<AppUsage>) -> ProcessSnapshot {
    ProcessSnapshot {
        at,
        apps,
        system_bucket_bytes: 0,
        readable_count: 1,
        unreadable_count: 0,
        logical_cpus: 10,
        present_system: Vec::new(),
    }
}

/// A stream of samples: `sample` is the template, mutated between steps.
pub struct Stream {
    pub engine: HealthEngine,
    pub base: Instant,
    pub sample: Sample,
    /// Apps of the next snapshot; `None` = no snapshot passed.
    pub apps: Option<Vec<AppUsage>>,
    pub snap: Option<ProcessSnapshot>,
    pub forecast: Option<Forecast>,
    pub last: Option<HealthReport>,
}

impl Stream {
    pub fn new() -> Self {
        let base = Instant::now();
        let mut sample = Sample {
            at: base,
            ..ok_sample()
        };
        // So little is left that off macOS a swap can count too (SPEC-0031 §3.3).
        sample.memory.used = sample.memory.total - 2 * GB;
        Self {
            engine: HealthEngine::new(),
            base,
            sample,
            apps: None,
            snap: None,
            forecast: None,
            last: None,
        }
    }

    pub fn t(&self, secs: u64) -> Instant {
        self.base + Duration::from_secs(secs)
    }

    /// A new fast sample at `secs`; `now = sample.at`, `wall = WALL0 + secs`.
    pub fn at(&mut self, secs: u64) -> &HealthReport {
        self.sample.at = self.t(secs);
        self.sample.wall = WALL0 + secs;
        self.eval(secs)
    }

    /// The same sample (same `at`) evaluated again at `secs`.
    pub fn republish(&mut self, secs: u64) -> &HealthReport {
        self.eval(secs)
    }

    /// Takes a new snapshot with `self.apps` at `secs` (used by the next step).
    pub fn take_snapshot(&mut self, secs: u64) {
        let apps = self.apps.clone().unwrap_or_default();
        self.snap = Some(snapshot(self.t(secs), apps));
    }

    fn eval(&mut self, secs: u64) -> &HealthReport {
        let now = self.t(secs);
        let r = self.engine.step(
            &self.sample,
            self.snap.as_ref(),
            self.forecast.as_ref(),
            now,
            WALL0 + secs,
        );
        check_leading(&r);
        self.last = Some(r);
        self.last.as_ref().unwrap()
    }

    /// Steps every 5 s in `from..=to`; returns the last report.
    pub fn run(&mut self, from: u64, to: u64) -> HealthReport {
        let mut secs = from;
        while secs <= to {
            self.at(secs);
            secs += 5;
        }
        self.last.clone().unwrap()
    }

    /// Steps every 5 s with a snapshot every 30 s (at multiples of 30).
    pub fn run_with_snapshots(&mut self, from: u64, to: u64) -> HealthReport {
        let mut secs = from;
        while secs <= to {
            if secs.is_multiple_of(30) {
                self.take_snapshot(secs);
            }
            self.at(secs);
            secs += 5;
        }
        self.last.clone().unwrap()
    }
}

/// SPEC-0031 AC-9: what the cause tables of a system must agree on.
pub fn check_tables(dictionary: &[Entry], names: &[&str], order: &[CauseId]) {
    let mut seen = Vec::new();
    for (i, e) in dictionary.iter().enumerate() {
        assert!(dictionary[..i].iter().all(|d| d.id != e.id), "{:?}", e.id);
        assert_eq!(order.contains(&e.id), !e.presence.is_empty(), "{:?}", e.id);
        for list in [e.measured, e.presence] {
            for (j, name) in list.iter().enumerate() {
                assert!(!list[..j].contains(name), "{name} twice in {:?}", e.id);
                let elsewhere = dictionary.iter().filter(|d| d.id != e.id);
                for d in elsewhere {
                    assert!(!d.measured.contains(name), "{name} also in {:?}", d.id);
                    assert!(!d.presence.contains(name), "{name} also in {:?}", d.id);
                }
            }
        }
        seen.extend_from_slice(e.presence);
    }
    assert_eq!(names, seen, "the list of the process collector");
    let in_table = dictionary.iter().map(|e| e.id);
    let expected: Vec<_> = in_table.filter(|id| order.contains(id)).collect();
    assert_eq!(order, expected, "the order of the table");
}

/// SPEC-0029 AC-6, on every step of every engine test: a card has a reason
/// exactly when its level is not Ok, and of that level's severity. The tooltip
/// and VoiceOver use the first reason of the list: it is its card's.
pub fn check_leading(r: &HealthReport) {
    for (lead, level) in [
        (&r.leading.memory, r.dims.memory.level),
        (&r.leading.cpu, r.dims.cpu.level),
    ] {
        let severity = match level {
            Level::Ok => None,
            Level::Strained => Some(Severity::Strained),
            Level::Critical => Some(Severity::Critical),
        };
        assert_eq!(lead.as_ref().map(|l| l.reason.severity), severity);
    }
    let first = r.reasons.first();
    let card = match first.map(|x| x.dimension) {
        Some(Dimension::Memory) => &r.leading.memory,
        Some(Dimension::Cpu) => &r.leading.cpu,
        _ => return,
    };
    assert_eq!(first, card.as_ref().map(|l| &l.reason));
}

pub fn kinds(r: &HealthReport) -> Vec<&'static str> {
    r.reasons.iter().map(|x| x.kind.name()).collect()
}

pub fn has(r: &HealthReport, kind: &ReasonKind) -> bool {
    r.reasons.iter().any(|x| &x.kind == kind)
}

pub fn levels(r: &HealthReport) -> (Level, Level, Level) {
    (r.verdict, r.dims.memory.level, r.dims.cpu.level)
}
