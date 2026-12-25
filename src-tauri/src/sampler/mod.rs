//! The sampler (SPEC-0004): a utility-QoS thread that reads the system values
//! the menu bar needs, on a schedule that follows the panel, sleep and wake.
//! The latest values live in `AppState`; after each tick a `Publisher` runs.

pub mod cpu;
pub mod disk;
pub mod drift;
mod front_tracker;
pub mod frontmost;
mod maths;
pub mod memory;
mod observers;
pub mod schedule;
pub mod sysctl;
pub mod system;
mod system_types;
pub mod worker;

#[cfg(test)]
mod live_tests;

use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::Instant;

use tauri::{AppHandle, Manager};

use crate::state::AppState;

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// When the fast job read memory and CPU.
    pub at: Instant,
    /// Unix seconds, for logs and the M2 daily samples.
    pub wall: u64,
    pub memory: MemorySample,
    pub cpu: CpuSample,
    /// Own, slower cadence; last value carried; `None` until both reads succeeded.
    pub disk: Option<DiskSample>,
    pub thermal: ThermalState,
    pub low_power: bool,
    pub uptime_secs: u64,
    /// 0 at start, +1 on every wake rebaseline (`DidWake`, safety net);
    /// carried in disk-only republishes (SPEC-0007 §3.9).
    pub epoch: u32,
    /// The frontmost pid at the fast read plus every pid activated since the
    /// previous fast read, deduplicated (SPEC-0007 §3.9).
    pub front_pids: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MemorySample {
    /// `kern.memorystatus_vm_pressure_level` 1/2/4.
    pub pressure: PressureLevel,
    /// 100 − `kern.memorystatus_level`, clamped to 0..=100.
    pub pressure_pct: u8,
    /// Bytes, `hw.memsize`.
    pub total: u64,
    /// app + wired + compressed.
    pub used: u64,
    pub app: u64,
    pub wired: u64,
    pub compressed: u64,
    pub cached: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    /// Bytes per second since the previous fast tick; 0.0 on the first tick and after wake.
    pub swapouts_per_sec: f64,
    /// Cumulative swapped-out bytes since boot (the M2 engine's swap input).
    pub swapouts_total: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressureLevel {
    Normal,
    Warn,
    Critical,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CpuSample {
    /// 0..=100 of the whole Mac (all cores).
    pub total_pct: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskSample {
    /// `NSURLVolumeTotalCapacityKey` on "/".
    pub capacity: u64,
    /// `NSURLVolumeAvailableCapacityForImportantUsageKey` on "/" (Finder's number).
    pub available: u64,
    /// `statfs("/System/Volumes/Data")`: `f_bavail × f_bsize`.
    pub real_free: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalState {
    Nominal,
    Fair,
    Serious,
    Critical,
}

/// Messages from the main thread (panel, observers) to the worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    PanelShown,
    PanelHidden,
    WillSleep,
    DidWake,
    SystemChanged,
}

/// Managed state: the way into the worker.
pub struct SamplerHandle {
    tx: Sender<Msg>,
}

/// Sends `msg` to the sampler. Never blocks; a no-op (debug log) before `spawn`.
pub fn notify(app: &AppHandle, msg: Msg) {
    match app.try_state::<SamplerHandle>() {
        Some(handle) => {
            if handle.tx.send(msg).is_err() {
                log::error!("sampler: thread is gone, {msg:?} dropped");
            }
        }
        None => log::debug!("sampler: not started, {msg:?} ignored"),
    }
}

/// Called after each wake that ran a job, with an unlocked clone of `AppState`.
/// Returns `RenderOutcome.elevate_processes` (§3.6 rule 9). Implemented by
/// `tray::TrayPublisher` (SPEC-0006).
pub trait Publisher: Send + 'static {
    fn publish(&mut self, state: &AppState) -> bool;
}

/// Starts the thread, registers the observers and manages `SamplerHandle`.
/// `setup()` calls it last. Must run on the main thread (observers, §3.8).
/// `fake_disk` is SPEC-0012's debug-only override: every built sample carries
/// it instead of the real disk.
pub fn spawn(
    app: &AppHandle,
    publisher: impl Publisher,
    fake_disk: Option<DiskSample>,
) -> std::io::Result<()> {
    let (tx, rx) = mpsc::channel();
    let front = Arc::new(frontmost::FrontSource::default());
    frontmost::seed(&front);
    let thread_app = app.clone();
    let thread_front = Arc::clone(&front);
    std::thread::Builder::new()
        .name("breathbar-sampler".into())
        .spawn(move || worker::run(thread_app, rx, publisher, thread_front, fake_disk))?;
    observers::register(&tx, &front);
    app.manage(SamplerHandle { tx });
    Ok(())
}
