//! Power, uptime and the clocks of Linux (SPEC-0031 §3.7). Same functions as
//! `system.rs`.

use std::fs;
use std::io::ErrorKind;
use std::sync::Once;
use std::time::Duration;

use super::ThermalState;
use super::sysctl::{CollectError, io};
pub use super::system_types::{SystemRead, now_unix};

const UPTIME: &str = "/proc/uptime";
/// Written by the firmware driver; the power menu of the desktop changes it.
const PLATFORM_PROFILE: &str = "/sys/firmware/acpi/platform_profile";

/// Only macOS wakes without telling (SPEC-0004 rule 10).
pub fn display_asleep() -> bool {
    false
}

fn clock(id: libc::clockid_t) -> Option<Duration> {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid out-pointer; an unknown clock only gives an error.
    let rc = unsafe { libc::clock_gettime(id, &mut t) };
    if rc != 0 {
        return None;
    }
    Some(Duration::new(
        u64::try_from(t.tv_sec).ok()?,
        u32::try_from(t.tv_nsec).ok()?,
    ))
}

/// How long the computer slept since it started; `None`: unknown.
pub fn time_asleep() -> Option<Duration> {
    let awake = clock(libc::CLOCK_MONOTONIC)?;
    Some(clock(libc::CLOCK_BOOTTIME)?.saturating_sub(awake))
}

/// The power saver of the firmware. Many computers have no such file: `false`.
fn low_power() -> bool {
    static FAILED: Once = Once::new();
    match fs::read_to_string(PLATFORM_PROFILE) {
        Ok(profile) => is_low_power(&profile),
        Err(e) => {
            if e.kind() != ErrorKind::NotFound {
                FAILED.call_once(|| log::warn!("sampler: power mode not readable ({e})"));
            }
            false
        }
    }
}

fn is_low_power(profile: &str) -> bool {
    profile.trim() == "low-power"
}

/// The first number: seconds since the start, sleep included.
fn uptime_secs(text: &str) -> Option<u64> {
    text.split_whitespace()
        .next()?
        .split('.')
        .next()?
        .parse()
        .ok()
}

/// Reads power mode and uptime. Heat is not measured here: `Nominal`, which
/// raises no level and stops nothing.
pub fn read(
    _last_thermal: Option<ThermalState>,
) -> Result<(SystemRead, Option<CollectError>), CollectError> {
    let text = fs::read_to_string(UPTIME).map_err(|e| io(UPTIME, &e))?;
    let read = SystemRead {
        thermal: ThermalState::Nominal,
        low_power: low_power(),
        uptime_secs: uptime_secs(&text).ok_or(CollectError::Parse { what: UPTIME })?,
    };
    Ok((read, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_and_power_mode() {
        assert_eq!(uptime_secs("350735.47 234388.90\n"), Some(350_735));
        assert_eq!(uptime_secs("0.05 0.00\n"), Some(0));
        assert_eq!(uptime_secs(""), None);
        assert_eq!(uptime_secs("x 1\n"), None);
        assert!(is_low_power("low-power\n"));
        for other in ["balanced\n", "performance\n", "balanced-performance\n", ""] {
            assert!(!is_low_power(other), "{other:?}");
        }
    }
}
