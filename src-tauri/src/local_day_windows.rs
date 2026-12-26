//! The local calendar date on Windows (SPEC-0031 §3.7), for `forecast_io`.

use crate::health::forecast::LocalDay;

/// The local date of `unix` (Unix seconds). `None`: no point that day.
// SPEC-0031 fills this.
pub fn local_day(_unix: u64) -> Option<LocalDay> {
    None
}
