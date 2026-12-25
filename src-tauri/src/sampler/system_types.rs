//! What the system part of a fast tick reads, and the wall clock (SPEC-0004
//! §3.5). The reads are in `system`.

use std::time::{SystemTime, UNIX_EPOCH};

use super::ThermalState;

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// What the system part of a fast tick reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemRead {
    pub thermal: ThermalState,
    pub low_power: bool,
    pub uptime_secs: u64,
}
