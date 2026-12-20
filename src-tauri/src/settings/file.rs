//! The settings file (SPEC-0013 §3.2): `settings.json` in the app data
//! folder, versioned, written atomically with `std::fs` (no store plugin).
//!
//! `{ "version": 1, "language": "system", "textSize": "normal", "displayMode": "a", "trayMetric": "memory",`
//! `"scanDownloads": false, "scanNodeModules": false }`

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::{DisplayMode, LanguagePref, Settings, TextSize, TrayMetric};

pub const FILE_NAME: &str = "settings.json";
/// Where an unreadable file is moved (replacing an older one).
pub const BAD_FILE_NAME: &str = "settings.bad.json";
pub const VERSION: u64 = 1;

#[derive(Debug, PartialEq, Eq)]
pub enum SettingsFileError {
    /// Not JSON, not an object, or an unknown value.
    Json(String),
    /// `version` missing or not 1.
    Version(Option<u64>),
}

impl fmt::Display for SettingsFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "invalid settings: {e}"),
            Self::Version(Some(v)) => write!(f, "unsupported version {v}"),
            Self::Version(None) => f.write_str("no version"),
        }
    }
}

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    File(SettingsFileError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::File(e) => write!(f, "{e}"),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OnDisk {
    version: u64,
    language: LanguagePref,
    text_size: TextSize,
    display_mode: DisplayMode,
    tray_metric: TrayMetric,
    scan_downloads: bool,
    scan_node_modules: bool,
}

/// PURE. Adds `"version": 1`; field order is fixed.
pub fn to_json(s: &Settings) -> String {
    let on_disk = OnDisk {
        version: VERSION,
        language: s.language,
        text_size: s.text_size,
        display_mode: s.display_mode,
        tray_metric: s.tray_metric,
        scan_downloads: s.scan_downloads,
        scan_node_modules: s.scan_node_modules,
    };
    serde_json::to_string(&on_disk).expect("settings always serialise")
}

/// PURE. Missing fields take their default, unknown fields are ignored; a
/// version other than 1, invalid JSON or an unknown value is an error.
pub fn from_json(text: &str) -> Result<Settings, SettingsFileError> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| SettingsFileError::Json(e.to_string()))?;
    let Value::Object(map) = &value else {
        return Err(SettingsFileError::Json("not an object".into()));
    };
    match map.get("version").and_then(Value::as_u64) {
        Some(VERSION) => {}
        other => return Err(SettingsFileError::Version(other)),
    }
    serde_json::from_value(value).map_err(|e| SettingsFileError::Json(e.to_string()))
}

/// A missing file means the defaults (and nothing is written).
pub fn load(path: &Path) -> Result<Settings, LoadError> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map_err(|e| SettingsFileError::Json(e.to_string()))
            .and_then(|text| from_json(&text))
            .map_err(LoadError::File),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(LoadError::Io(e)),
    }
}

/// Atomic: `<file>.tmp`, `sync_all`, `rename` (`atomic_file`).
pub fn save(path: &Path, s: &Settings) -> io::Result<()> {
    crate::atomic_file::write_atomic(path, to_json(s).as_bytes())
}

/// The setup helper: an unreadable file is moved aside and the defaults are
/// used; any other I/O error means no saving this run (`None` path).
pub fn open(path: Option<PathBuf>) -> (Settings, Option<PathBuf>) {
    let Some(path) = path else {
        return (Settings::default(), None);
    };
    match load(&path) {
        Ok(s) => (s, Some(path)),
        Err(LoadError::File(e)) => {
            let bad = path.with_file_name(BAD_FILE_NAME);
            if let Err(rename) = fs::rename(&path, &bad) {
                log::error!("settings: could not move the unreadable file aside: {rename}");
            }
            log::error!("settings: file unreadable ({e}), moved aside");
            (Settings::default(), Some(path))
        }
        Err(LoadError::Io(e)) => {
            log::error!("settings: file not readable ({e}), changes apply to this run only");
            (Settings::default(), None)
        }
    }
}

/// `<app data>/settings.json`; in debug builds `BREATHBAR_SETTINGS` replaces
/// it, so checks never touch the real file. `None` (logged) without a folder.
pub fn settings_path(app_data_dir: Result<PathBuf, String>) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(p) = std::env::var_os("BREATHBAR_SETTINGS") {
        log::info!("settings: path overridden by BREATHBAR_SETTINGS");
        return Some(PathBuf::from(p));
    }
    match app_data_dir {
        Ok(dir) => Some(dir.join(FILE_NAME)),
        Err(e) => {
            log::error!("settings: no app data folder ({e}), changes apply to this run only");
            None
        }
    }
}
