//! Power, uptime and the clocks of Linux (SPEC-0031 §3.7). Same functions as
//! `system.rs`.

use std::time::Duration;

use super::ThermalState;
use super::sysctl::CollectError;
pub use super::system_types::{SystemRead, now_unix};

/// Only macOS wakes without telling (SPEC-0004 rule 10).
pub fn display_asleep() -> bool {
    false
}

/// How long the computer slept since it started; `None`: unknown.
// SPEC-0031 fills this: `CLOCK_BOOTTIME` − `CLOCK_MONOTONIC`.
pub fn time_asleep() -> Option<Duration> {
    None
}

/// Reads power mode and uptime.
// SPEC-0031 fills this.
pub fn read(
    _last_thermal: Option<ThermalState>,
) -> Result<(SystemRead, Option<CollectError>), CollectError> {
    Err(CollectError::Parse {
        what: "system (not measured on this system yet)",
    })
}
