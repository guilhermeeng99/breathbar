//! The local calendar date on Windows (SPEC-0031 §3.7), for `forecast_io`.

use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

use crate::health::forecast::LocalDay;

/// Seconds from 1601, where `FILETIME` starts, to 1970.
const EPOCH_GAP_SECS: u64 = 11_644_473_600;
/// `FILETIME` counts in steps of 100 ns.
const UNITS_PER_SEC: u64 = 10_000_000;

/// The local date of `unix` (Unix seconds), in the time zone that Windows has
/// now. `None`: no point that day.
pub fn local_day(unix: u64) -> Option<LocalDay> {
    let units = unix
        .checked_add(EPOCH_GAP_SECS)?
        .checked_mul(UNITS_PER_SEC)?;
    let time = FILETIME {
        dwLowDateTime: units as u32, // the low half, on purpose
        dwHighDateTime: (units >> 32) as u32,
    };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: `time` and `utc` are valid for the call.
    unsafe { FileTimeToSystemTime(&time, &mut utc) }.ok()?;
    // SAFETY: no time zone means the current one; both times are valid.
    unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) }.ok()?;
    LocalDay::from_ymd(local.wYear.into(), local.wMonth.into(), local.wDay.into())
}
