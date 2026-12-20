//! Opening System Settings for the user (SPEC-0012 §3.8, added by SPEC-0010
//! §3.6 because it landed first). A closed list of targets: the WebView sends
//! an enum, the URL is built here, and `NSWorkspace` opens it. SPEC-0012 adds
//! `open_activity_monitor` next to it.

use std::sync::mpsc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::panel::{self, HideReason};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsPane {
    Storage,
}

pub fn settings_url(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::Storage => "x-apple.systempreferences:com.apple.settings.Storage",
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OpenError {
    NotOpened,
    MainThreadUnavailable,
}

/// Runs `f` on the main thread and waits for its answer: inline when already
/// there; otherwise queued, with a 2 s timeout. The queued path is never
/// taken from the main thread, so it cannot deadlock.
fn on_main_sync(
    app: &AppHandle,
    f: impl FnOnce(MainThreadMarker) -> bool + Send + 'static,
) -> Result<bool, OpenError> {
    if let Some(mtm) = MainThreadMarker::new() {
        log::debug!("system_links: inline");
        return Ok(f(mtm));
    }
    log::debug!("system_links: queued");
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        if let Some(mtm) = MainThreadMarker::new() {
            let _ = tx.send(f(mtm));
        }
    })
    .map_err(|_| OpenError::MainThreadUnavailable)?;
    rx.recv_timeout(Duration::from_secs(2))
        .map_err(|_| OpenError::MainThreadUnavailable)
}

fn open_url(app: &AppHandle, url: &'static str) -> Result<(), OpenError> {
    let opened = on_main_sync(app, move |_mtm| {
        NSURL::URLWithString(&NSString::from_str(url))
            .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
    })?;
    if opened {
        Ok(())
    } else {
        Err(OpenError::NotOpened)
    }
}

/// Opens one System Settings pane; on success the panel hides (`Handoff`).
#[tauri::command]
pub fn open_system_settings(app: AppHandle, pane: SettingsPane) -> Result<(), OpenError> {
    let target = match pane {
        SettingsPane::Storage => "storage",
    };
    match open_url(&app, settings_url(pane)) {
        Ok(()) => {
            log::info!("system_links: opened {target}");
            panel::hide(&app, HideReason::Handoff);
            Ok(())
        }
        Err(err) => {
            log::error!("system_links: could not open {target} ({err:?})");
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pane_accepts_only_known_names() {
        let ok: SettingsPane = serde_json::from_str("\"storage\"").unwrap();
        assert_eq!(ok, SettingsPane::Storage);
        for bad in [
            "\"Storage\"",
            "\"x-apple.systempreferences:com.apple.settings.Storage\"",
            "\"../x\"",
            "\"\"",
        ] {
            assert!(serde_json::from_str::<SettingsPane>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn storage_url() {
        assert_eq!(
            settings_url(SettingsPane::Storage),
            "x-apple.systempreferences:com.apple.settings.Storage"
        );
    }

    #[test]
    fn errors_serialise_as_strings() {
        assert_eq!(
            serde_json::to_string(&OpenError::NotOpened).unwrap(),
            "\"notOpened\""
        );
        assert_eq!(
            serde_json::to_string(&OpenError::MainThreadUnavailable).unwrap(),
            "\"mainThreadUnavailable\""
        );
    }

    #[test]
    fn acl_lists_commands() {
        let manifest = include_str!("../build.rs");
        let capability = include_str!("../capabilities/main.json");
        assert!(manifest.contains("\"open_system_settings\""));
        assert!(capability.contains("\"allow-open-system-settings\""));
    }
}
