//! Thermal state, Low Power Mode and uptime (SPEC-0004 §3.5).

use std::time::{SystemTime, UNIX_EPOCH};

use objc2_core_graphics::{CGDisplayIsAsleep, CGMainDisplayID};
use objc2_foundation::NSProcessInfo;

use super::ThermalState;
use super::sysctl::{self, CollectError};

pub fn thermal(raw: isize) -> Result<ThermalState, CollectError> {
    match raw {
        0 => Ok(ThermalState::Nominal),
        1 => Ok(ThermalState::Fair),
        2 => Ok(ThermalState::Serious),
        3 => Ok(ThermalState::Critical),
        other => Err(CollectError::Unexpected {
            what: "thermal state",
            value: other as i64,
        }),
    }
}

/// Used only after `thermal` failed: never a silent `Nominal`.
pub fn thermal_fallback(raw: isize, last: Option<ThermalState>) -> ThermalState {
    if raw > 3 {
        ThermalState::Critical
    } else {
        last.unwrap_or(ThermalState::Fair)
    }
}

/// Seconds since boot; a clock set before the boot time gives 0.
pub fn uptime_secs(now_unix: u64, boot_sec: i64) -> u64 {
    let boot = u64::try_from(boot_sec).unwrap_or(0);
    now_unix.saturating_sub(boot)
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The main display sleeps in a dark wake and with the lid closed; a Mac with
/// no display counts as awake.
pub fn display_asleep() -> bool {
    CGDisplayIsAsleep(CGMainDisplayID())
}

/// What the system part of a fast tick reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemRead {
    pub thermal: ThermalState,
    pub low_power: bool,
    pub uptime_secs: u64,
}

/// Reads thermal state, Low Power Mode and uptime. An unknown thermal value only
/// affects `thermal`; its error is returned for logging.
pub fn read(
    last_thermal: Option<ThermalState>,
) -> Result<(SystemRead, Option<CollectError>), CollectError> {
    let info = NSProcessInfo::processInfo();
    let raw = info.thermalState().0;
    let (thermal, error) = match thermal(raw) {
        Ok(t) => (t, None),
        Err(e) => (thermal_fallback(raw, last_thermal), Some(e)),
    };
    let boot = sysctl::read::<libc::timeval>(c"kern.boottime")?;
    Ok((
        SystemRead {
            thermal,
            low_power: info.isLowPowerModeEnabled(),
            uptime_secs: uptime_secs(now_unix(), boot.tv_sec),
        },
        error,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thermal_states() {
        assert_eq!(thermal(0).unwrap(), ThermalState::Nominal);
        assert_eq!(thermal(1).unwrap(), ThermalState::Fair);
        assert_eq!(thermal(2).unwrap(), ThermalState::Serious);
        assert_eq!(thermal(3).unwrap(), ThermalState::Critical);
        assert!(thermal(4).is_err());
    }

    #[test]
    fn thermal_fallbacks() {
        assert_eq!(thermal_fallback(4, None), ThermalState::Critical);
        assert_eq!(
            thermal_fallback(-1, Some(ThermalState::Nominal)),
            ThermalState::Nominal
        );
        assert_eq!(thermal_fallback(-1, None), ThermalState::Fair);
    }

    #[test]
    fn uptime() {
        assert_eq!(uptime_secs(1_000, 400), 600);
        assert_eq!(uptime_secs(400, 1_000), 0, "clock before boot");
        assert_eq!(uptime_secs(400, -5), 400);
    }
}
