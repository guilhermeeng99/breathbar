//! The process snapshot on Windows (SPEC-0032 §3.2, §3.3), with the `new` and
//! `refresh` of macOS. Runs on the sampler thread only.

use std::fmt;
use std::time::Instant;

use super::aggregate::{RawProc, Row, aggregate};
use super::{ProcessSnapshot, present_system, should_refresh};

#[derive(Debug)]
pub enum ProcessError {
    NotYet,
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotYet => f.write_str("processes are not read on this system yet"),
        }
    }
}

pub struct ProcessSampler {
    logical_cpus: u32,
    last_refresh: Option<Instant>,
}

impl ProcessSampler {
    // SPEC-0032 fills this: the call, the check on our own entry, the fallback, and
    // the priming refresh. Until then the panel says the apps are unavailable.
    pub fn new() -> Result<Self, ProcessError> {
        Err(ProcessError::NotYet)
    }

    /// `None` when refused by the 200 ms guard.
    pub fn refresh(&mut self, used_bytes: u64) -> Option<ProcessSnapshot> {
        if !should_refresh(self.last_refresh, Instant::now()) {
            return None;
        }
        let started = Instant::now();
        let procs = self.collect();
        let (apps, totals) = aggregate(
            &procs,
            used_bytes,
            self.logical_cpus,
            |p| (name_row(p), false),
            |_, _| false,
        );
        Some(ProcessSnapshot {
            at: started,
            apps,
            system_bucket_bytes: totals.system_bucket_bytes,
            readable_count: totals.readable_count,
            unreadable_count: totals.unreadable_count,
            logical_cpus: self.logical_cpus,
            present_system: present_system(&procs),
        })
    }

    // SPEC-0032 fills this: `ffi::processes`, then `classify_windows::places`.
    fn collect(&mut self) -> Vec<RawProc> {
        self.last_refresh = Some(Instant::now());
        Vec::new()
    }
}

/// Rule 9 without a path. SPEC-0032 replaces it with the `Row` of its place.
fn name_row(p: &RawProc) -> Row {
    Row {
        key: format!("name:{}", p.name),
        name: p.name.clone(),
        bundle_id: None,
        bundle_path: None,
        own_row: false,
    }
}
