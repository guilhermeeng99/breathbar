//! IMPURE side of the disk forecast (SPEC-0008 §3.2, §3.6): the local date
//! through `localtime_r`, and the history file. Kept outside the pure
//! `health/` module (SPEC-0007 §3.1). The engine never calls this; the tray
//! publisher and `setup` do.

use std::fmt;
use std::fs;
use std::io;
#[cfg(unix)]
use std::mem::MaybeUninit;
use std::path::{Path, PathBuf};

use crate::health::forecast::DiskHistory;
#[cfg(unix)]
use crate::health::forecast::LocalDay;
use crate::health::forecast::history::HistoryError;

#[cfg(target_os = "windows")]
#[path = "local_day_windows.rs"]
mod local_day_windows;
#[cfg(target_os = "windows")]
pub use local_day_windows::local_day;

/// The history file name inside the app data folder.
pub const FILE_NAME: &str = "disk-history.json";
/// Where an unreadable history is moved (replacing an older one).
pub const BAD_FILE_NAME: &str = "disk-history.bad.json";

/// The local calendar date of `unix`, as `localtime_r` sees it.
#[cfg(unix)]
pub fn local_day(unix: u64) -> Option<LocalDay> {
    // Linux reads the time zone only once by itself; the user may travel.
    // SAFETY: `tzset` takes no argument; it locks its own state.
    #[cfg(target_os = "linux")]
    unsafe {
        libc::tzset()
    };
    let t = libc::time_t::try_from(unix).ok()?;
    let mut tm = MaybeUninit::<libc::tm>::zeroed();
    // SAFETY: both pointers are valid for the call; localtime_r is thread-safe
    // and writes only `tm`.
    let r = unsafe { libc::localtime_r(&t, tm.as_mut_ptr()) };
    if r.is_null() {
        return None;
    }
    // SAFETY: localtime_r returned non-null, so it filled `tm` (and it was zeroed).
    let tm = unsafe { tm.assume_init() };
    LocalDay::from_ymd(
        tm.tm_year + 1900,
        u32::try_from(tm.tm_mon + 1).ok()?,
        u32::try_from(tm.tm_mday).ok()?,
    )
}

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    History(HistoryError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::History(e) => write!(f, "{e}"),
        }
    }
}

/// A missing file is an empty history. Bytes that are not UTF-8 are a content
/// problem (`History`, moved aside by `open`), not an I/O error.
pub fn load(path: &Path) -> Result<DiskHistory, LoadError> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map_err(|e| HistoryError::Json(e.to_string()))
            .and_then(|text| DiskHistory::from_json(&text))
            .map_err(LoadError::History),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(DiskHistory::default()),
        Err(e) => Err(LoadError::Io(e)),
    }
}

/// Atomic (`atomic_file::write_atomic`, shared with the settings file).
pub fn save(path: &Path, history: &DiskHistory) -> io::Result<()> {
    crate::atomic_file::write_atomic(path, history.to_json().as_bytes())
}

/// `save` plus one `error!` on failure; no retry (the next change tries again).
pub fn save_logged(path: &Path, history: &DiskHistory) {
    match save(path, history) {
        Ok(()) => log::debug!(
            "forecast: history saved ({} points)",
            history.points().len()
        ),
        Err(e) => log::error!("forecast: history not saved: {e}"),
    }
}

/// The setup helper (§3.6): loads the history at `path`. An unreadable file is
/// moved aside and an empty history used; an I/O error disables saving for
/// this run (`None` path). `path == None` means no persistence.
pub fn open(path: Option<PathBuf>) -> (DiskHistory, Option<PathBuf>) {
    let Some(path) = path else {
        return (DiskHistory::default(), None);
    };
    match load(&path) {
        Ok(h) => {
            log::debug!("forecast: history loaded ({} points)", h.points().len());
            (h, Some(path))
        }
        Err(LoadError::History(e)) => {
            let bad = path.with_file_name(BAD_FILE_NAME);
            if let Err(rename) = fs::rename(&path, &bad) {
                log::error!("forecast: could not move the unreadable history aside: {rename}");
            }
            log::error!("forecast: history unreadable ({e}), moved aside");
            (DiskHistory::default(), Some(path))
        }
        Err(LoadError::Io(e)) => {
            log::error!("forecast: history not readable ({e}), not saving this run");
            (DiskHistory::default(), None)
        }
    }
}

/// `<app data>/disk-history.json`; in debug builds `BREATHBAR_DISK_HISTORY`
/// replaces it (SPEC-0008 AC-14). `None` (logged) without a data folder.
pub fn history_path(app_data_dir: Result<PathBuf, String>) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Ok(p) = std::env::var("BREATHBAR_DISK_HISTORY") {
        log::info!("forecast: history path overridden by BREATHBAR_DISK_HISTORY");
        return Some(PathBuf::from(p));
    }
    match app_data_dir {
        Ok(dir) => Some(dir.join(FILE_NAME)),
        Err(e) => {
            log::error!("forecast: no app data folder ({e}), running without history");
            None
        }
    }
}

#[cfg(test)]
#[path = "forecast_io_tests.rs"]
mod tests;
