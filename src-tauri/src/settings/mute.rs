//! `set_app_muted` (SPEC-0015 §3.7): the muted-apps list. Rust resolves the
//! name from its own process snapshot; the WebView sends only the key.

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::apply::{self, UpdateError};
use super::{MAX_MUTED, MUTED_KEY_MAX, MUTED_NAME_MAX, MutedApp, Settings, SettingsView};
use crate::processes::ProcessSnapshot;
use crate::state::{self, SharedAppState};

/// Serialises as `"unknown"` | `"full"` | `"save"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MuteError {
    /// Muting a key that is not in the current snapshot, or one the settings
    /// file could not hold (empty or over `MUTED_KEY_MAX` bytes).
    Unknown,
    /// `MAX_MUTED` entries already.
    Full,
    Save,
}

/// PURE. The next settings for a mute change. `name` is the snapshot's name
/// for `key` (`None` = not in the snapshot); only muting needs it.
pub fn next(
    current: &Settings,
    key: &str,
    muted: bool,
    name: Option<&str>,
) -> Result<Settings, MuteError> {
    let mut next = current.clone();
    if !muted {
        next.muted_apps.retain(|m| m.key != key);
        return Ok(next);
    }
    let Some(name) = name else {
        return Err(MuteError::Unknown);
    };
    // The reader (`file::check_muted`) rejects such keys as a damaged file, so
    // the writer must never store one.
    if key.is_empty() || key.len() > MUTED_KEY_MAX {
        return Err(MuteError::Unknown);
    }
    if current.is_muted(key) {
        return Ok(next);
    }
    if current.muted_apps.len() >= MAX_MUTED {
        return Err(MuteError::Full);
    }
    next.muted_apps.push(MutedApp {
        key: key.to_owned(),
        name: name.chars().take(MUTED_NAME_MAX).collect(),
    });
    Ok(next)
}

/// PURE. The snapshot's name for `key` (an `AppUsage.key`).
pub fn snapshot_name(processes: Option<&ProcessSnapshot>, key: &str) -> Option<String> {
    processes
        .and_then(|p| p.apps.iter().find(|a| a.key == key))
        .map(|a| a.name.clone())
}

/// `UpdateError<MuteError>` → the command's error.
pub fn mute_error(e: UpdateError<MuteError>) -> MuteError {
    match e {
        UpdateError::Rejected(e) => e,
        UpdateError::Save => MuteError::Save,
    }
}

/// The command body: resolve the name (brief `AppState` lock, released
/// before the settings lock), then the shared apply chain.
pub fn set_app_muted(app: &AppHandle, key: &str, muted: bool) -> Result<SettingsView, MuteError> {
    let name = if muted {
        let shared = app.state::<SharedAppState>();
        let guard = state::lock(&shared);
        snapshot_name(guard.processes.as_ref(), key)
    } else {
        None
    };
    apply::update(app, |s| next(s, key, muted, name.as_deref())).map_err(mute_error)
}
