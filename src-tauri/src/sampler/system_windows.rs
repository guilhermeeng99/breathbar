//! Power, uptime and the clocks of Windows (SPEC-0031 §3.7). Same functions as
//! `system.rs`.

use std::sync::Once;
use std::time::Duration;

use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;

use super::ThermalState;
use super::sysctl::{CollectError, os};
pub use super::system_types::{SystemRead, now_unix};

/// Only macOS wakes without telling (SPEC-0004 rule 10).
pub fn display_asleep() -> bool {
    false
}

/// Time since the start of Windows without sleep and hibernation. `Instant`
/// counts sleep here; on macOS and Linux it does not.
pub fn awake_time() -> Duration {
    let mut units = 0u64;
    // SAFETY: `units` is a valid out-pointer for the call.
    let ok = unsafe { QueryUnbiasedInterruptTime(&mut units) };
    if !ok.as_bool() {
        // Documented to fail only for a null pointer.
        log::error!("sampler: QueryUnbiasedInterruptTime failed");
    }
    from_100_ns(units)
}

/// Windows counts in steps of 100 ns.
fn from_100_ns(units: u64) -> Duration {
    Duration::new(units / 10_000_000, (units % 10_000_000) as u32 * 100)
}

/// Time since the start of Windows, sleep and hibernation included. It moves in
/// steps of up to 16 ms.
fn since_start() -> Duration {
    // SAFETY: no argument and no failure.
    Duration::from_millis(unsafe { GetTickCount64() })
}

/// How long the computer slept since it started; `None`: unknown.
pub fn time_asleep() -> Option<Duration> {
    let awake = awake_time();
    // The callers look for seconds; the two clocks agree to some 16 ms.
    (awake > Duration::ZERO).then(|| since_start().saturating_sub(awake))
}

/// Battery saver. A failure is "off", with one line per run: it is only a hint.
fn low_power() -> bool {
    static FAILED: Once = Once::new();
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid out-pointer for the call.
    match unsafe { GetSystemPowerStatus(&mut status) } {
        Ok(()) => status.SystemStatusFlag == 1,
        Err(e) => {
            let e = os("GetSystemPowerStatus", &e);
            FAILED.call_once(|| log::warn!("sampler: power mode not readable ({e})"));
            false
        }
    }
}

/// Reads power mode and uptime. Heat is not measured here: `Nominal`, which
/// raises no level and stops nothing.
pub fn read(
    _last_thermal: Option<ThermalState>,
) -> Result<(SystemRead, Option<CollectError>), CollectError> {
    let read = SystemRead {
        thermal: ThermalState::Nominal,
        low_power: low_power(),
        uptime_secs: since_start().as_secs(),
    };
    Ok((read, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_of_100_ns() {
        assert_eq!(from_100_ns(0), Duration::ZERO);
        assert_eq!(from_100_ns(1), Duration::from_nanos(100));
        assert_eq!(from_100_ns(15_000_000), Duration::from_millis(1_500));
        assert_eq!(from_100_ns(u64::MAX).as_secs(), u64::MAX / 10_000_000);
    }

    #[test]
    fn awake_time_moves_forward() {
        let before = awake_time();
        assert!(before > Duration::ZERO);
        std::thread::sleep(Duration::from_millis(50));
        let moved = awake_time() - before;
        assert!(moved >= Duration::from_millis(20), "{moved:?}");
        assert!(moved < Duration::from_secs(30), "{moved:?}");
    }
}
