//! The shared application state (SPEC-0004 §3.3): the latest sample, and from
//! SPEC-0005 the latest process snapshot.

use std::sync::{Mutex, MutexGuard};

use crate::processes::ProcessSnapshot;
use crate::sampler::Sample;

#[derive(Clone, Debug, Default)]
pub struct AppState {
    pub latest: Option<Sample>,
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
