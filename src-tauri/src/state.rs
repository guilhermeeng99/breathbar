//! The shared application state (SPEC-0004 §3.3): the latest sample, and from
//! SPEC-0005 the latest process snapshot, from SPEC-0007 the health report,
//! from SPEC-0009 the panel's sequence number, from SPEC-0018 the storage scan
//! and the access state (SPEC-0019's contract).

use std::sync::{Mutex, MutexGuard};

use crate::health::HealthReport;
use crate::privacy::AccessState;
use crate::processes::ProcessSnapshot;
use crate::sampler::Sample;
use crate::storage_scan::ScanState;

#[derive(Clone, Debug, Default)]
pub struct AppState {
    pub latest: Option<Sample>,
    pub processes: Option<ProcessSnapshot>,
    /// The latest report (SPEC-0007), for `get_snapshot` (SPEC-0009).
    pub health: Option<HealthReport>,
    /// +1 per published report, in the same lock that writes `health`; the
    /// panel keeps only a higher `seq` (SPEC-0009 §3.2).
    pub panel_seq: u64,
    /// The sample and processes `health` was computed from, written in the
    /// same lock: `get_snapshot` builds from these, never from `latest`, so
    /// one `seq` always names one set of data (SPEC-0009 §3.2).
    pub panel_source: Option<PanelSource>,
    /// `ProcessSampler::new()` failed: `processes` will stay `None`, so the
    /// panel says "unavailable" instead of "measuring" (SPEC-0011 §3.2).
    pub processes_unavailable: bool,
    /// The category scanner (SPEC-0018 §3.3). Written in brief locks only.
    pub storage_scan: ScanState,
    /// Full Disk Access and blocked places (SPEC-0019 §3.4).
    pub access: AccessState,
}

#[derive(Clone, Debug)]
pub struct PanelSource {
    pub sample: Sample,
    pub processes: Option<ProcessSnapshot>,
}

pub type SharedAppState = Mutex<AppState>;

/// Poison-tolerant lock, like panel.rs: a panic elsewhere must not stop
/// sampling. Never hold the guard across an AppKit, tray or Tauri call.
pub fn lock(state: &SharedAppState) -> MutexGuard<'_, AppState> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
