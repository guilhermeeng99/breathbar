//! The FR-18 open targets (SPEC-0012 §3.8): System Settings on a fixed pane
//! and Activity Monitor; plus the project page of the Settings window's
//! "Sobre" group (SPEC-0016 §3.5). The WebView passes an enum, never a URL; the URL is
//! built here and opened with `NSWorkspace` on the main thread. After a
//! successful open the panel hides with `HideReason::Handoff`.

use std::sync::mpsc;
use std::time::Duration;

#[cfg(target_os = "macos")]
use objc2::MainThreadMarker;
#[cfg(target_os = "macos")]
use objc2_app_kit::NSWorkspace;
#[cfg(target_os = "macos")]
use objc2_foundation::{NSString, NSURL};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

#[cfg(not(target_os = "macos"))]
use crate::links::{open_system_monitor as open_activity_monitor_app, open_url};
use crate::panel::{self, HideReason};

/// The panes the panel may open (SPEC-0012; SPEC-0019 §3.5 adds the two
/// privacy panes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsPane {
    Storage,
    FullDiskAccess,
    FilesAndFolders,
}

impl SettingsPane {
    /// The name used in logs (no user data).
    fn name(self) -> &'static str {
        match self {
            SettingsPane::Storage => "storage",
            SettingsPane::FullDiskAccess => "fullDiskAccess",
            SettingsPane::FilesAndFolders => "filesAndFolders",
        }
    }
}

/// The System Settings URL of `pane` (the extension's bundle identifier).
/// The privacy panes use the legacy id, which resolves on macOS 13–27; the
/// Files and Folders anchor may fall back to Privacy & Security's top
/// (SPEC-0019 §3.1-3), so the UI names that path in words too.
#[cfg(target_os = "macos")]
pub fn settings_url(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::Storage => "x-apple.systempreferences:com.apple.settings.Storage",
        SettingsPane::FullDiskAccess => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
        }
        SettingsPane::FilesAndFolders => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders"
        }
    }
}

#[cfg(target_os = "macos")]
const ACTIVITY_MONITOR_ID: &str = "com.apple.ActivityMonitor";

/// The source code page (`Cargo.toml` `repository`). Opened in the user's
/// browser; Breathbar itself makes no network call (ADR-0005).
pub const PROJECT_URL: &str = env!("CARGO_PKG_REPOSITORY");

/// Why an open failed; serialised as a string for the WebView.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OpenError {
    /// `NSWorkspace` refused, or the app or URL was not found.
    NotOpened,
    /// The main thread did not run the call within 2 s.
    MainThreadUnavailable,
}

/// Runs `f` on the main thread and waits for its result: inline when already
/// there, else queued with a 2 s timeout. The caller is then not the main
/// thread, so waiting cannot deadlock.
#[cfg(target_os = "macos")]
pub fn on_main_sync<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, OpenError> {
    if MainThreadMarker::new().is_some() {
        log::debug!("system_links: inline");
        return Ok(f());
    }
    log::debug!("system_links: queued");
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        // The receiver may have timed out; nothing to do then.
        let _ = tx.send(f());
    })
    .map_err(|_| OpenError::MainThreadUnavailable)?;
    rx.recv_timeout(Duration::from_secs(2))
        .map_err(|_| OpenError::MainThreadUnavailable)
}

/// The same name and answer off macOS (SPEC-0034 §3.8), where a thread of its
/// own waits: a program that is closed has to start first.
#[cfg(not(target_os = "macos"))]
pub fn on_main_sync<T: Send + 'static>(
    _app: &AppHandle,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, OpenError> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("breathbar-links".into())
        .spawn(move || {
            // The receiver may have timed out; nothing to do then.
            let _ = tx.send(f());
        })
        .map_err(|_| OpenError::MainThreadUnavailable)?;
    rx.recv_timeout(Duration::from_secs(5))
        .map_err(|_| OpenError::MainThreadUnavailable)
}

/// The page or tool for `pane`. The two privacy panes exist only on macOS.
#[cfg(not(target_os = "macos"))]
fn open_pane(pane: SettingsPane) -> bool {
    pane == SettingsPane::Storage && crate::links::open_storage()
}

/// `NSWorkspace.openURL` on a URL string. Main thread only.
#[cfg(target_os = "macos")]
fn open_url(url: &str) -> bool {
    match NSURL::URLWithString(&NSString::from_str(url)) {
        Some(url) => NSWorkspace::sharedWorkspace().openURL(&url),
        None => false,
    }
}

/// Launches or brings forward Activity Monitor. Main thread only.
#[cfg(target_os = "macos")]
fn open_activity_monitor_app() -> bool {
    let workspace = NSWorkspace::sharedWorkspace();
    match workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(ACTIVITY_MONITOR_ID))
    {
        Some(url) => workspace.openURL(&url),
        None => false,
    }
}

/// Logs the outcome and hides the panel after a success.
fn finish(app: &AppHandle, target: &str, result: Result<bool, OpenError>) -> Result<(), OpenError> {
    let result = result.and_then(|opened| opened.then_some(()).ok_or(OpenError::NotOpened));
    match result {
        Ok(()) => {
            log::info!("system_links: opened {target}");
            panel::hide(app, HideReason::Handoff);
        }
        Err(err) => log::error!("system_links: could not open {target} ({err:?})"),
    }
    result
}

/// Opens System Settings on `pane` (the manage button, the footer link and
/// SPEC-0010's storage suggestion).
#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub fn open_system_settings(app: AppHandle, pane: SettingsPane) -> Result<(), OpenError> {
    #[cfg(target_os = "macos")]
    let result = {
        let url = settings_url(pane);
        on_main_sync(&app, move || open_url(url))
    };
    #[cfg(not(target_os = "macos"))]
    let result = on_main_sync(&app, move || open_pane(pane));
    let result = finish(&app, pane.name(), result);
    if result.is_ok() {
        crate::privacy::note_settings_opened(&app, pane);
    }
    result
}

/// Opens Activity Monitor (the footer link).
#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub fn open_activity_monitor(app: AppHandle) -> Result<(), OpenError> {
    let result = on_main_sync(&app, open_activity_monitor_app);
    finish(&app, "activityMonitor", result)
}

/// Opens the project page ("Código no GitHub" in Settings › Sobre).
#[tauri::command(async)]
pub fn open_project_page(app: AppHandle) -> Result<(), OpenError> {
    let result = on_main_sync(&app, || open_url(PROJECT_URL));
    finish(&app, "projectPage", result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pane_accepts_only_known_names() {
        assert_eq!(
            serde_json::from_str::<SettingsPane>("\"storage\"").unwrap(),
            SettingsPane::Storage
        );
        for bad in [
            "\"Storage\"",
            "\"x-apple.systempreferences:com.apple.settings.Storage\"",
            "\"../x\"",
            "\"\"",
        ] {
            assert!(
                serde_json::from_str::<SettingsPane>(bad).is_err(),
                "{bad} must be rejected"
            );
        }
    }

    /// SPEC-0019 AC-5.
    #[cfg(target_os = "macos")]
    #[test]
    fn privacy_panes_and_urls() {
        for (json, pane, url) in [
            (
                "\"fullDiskAccess\"",
                SettingsPane::FullDiskAccess,
                "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
            ),
            (
                "\"filesAndFolders\"",
                SettingsPane::FilesAndFolders,
                "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders",
            ),
        ] {
            assert_eq!(serde_json::from_str::<SettingsPane>(json).unwrap(), pane);
            assert_eq!(settings_url(pane), url);
        }
        for bad in ["\"FullDiskAccess\"", "\"full_disk_access\"", "\"privacy\""] {
            assert!(serde_json::from_str::<SettingsPane>(bad).is_err(), "{bad}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn storage_url() {
        assert_eq!(
            settings_url(SettingsPane::Storage),
            "x-apple.systempreferences:com.apple.settings.Storage"
        );
    }

    #[test]
    fn errors_serialise_as_words() {
        assert_eq!(
            serde_json::to_value(OpenError::NotOpened).unwrap(),
            "notOpened"
        );
        assert_eq!(
            serde_json::to_value(OpenError::MainThreadUnavailable).unwrap(),
            "mainThreadUnavailable"
        );
    }

    /// SPEC-0016 AC-9.
    #[test]
    fn project_url_is_pinned() {
        assert_eq!(PROJECT_URL, "https://github.com/guilhermeeng99/breathbar");
        assert_eq!(PROJECT_URL, env!("CARGO_PKG_REPOSITORY"));
    }

    /// AC-9: both panel commands are in the app manifest and the panel
    /// capability; the project page (SPEC-0016) only in the Settings
    /// window's; no opener plugin.
    #[test]
    fn acl_lists_commands() {
        let build = include_str!("../build.rs");
        let main = include_str!("../capabilities/main.json");
        for (command, permission) in [
            ("open_system_settings", "allow-open-system-settings"),
            ("open_activity_monitor", "allow-open-activity-monitor"),
        ] {
            assert!(build.contains(&format!("\"{command}\"")), "{command}");
            assert!(main.contains(&format!("\"{permission}\"")), "{permission}");
        }
        let settings = include_str!("../capabilities/settings.json");
        assert!(build.contains("\"open_project_page\""));
        assert!(settings.contains("\"allow-open-project-page\""));
        assert!(!main.contains("allow-open-project-page"));
        for panel_only in ["allow-open-system-settings", "allow-open-activity-monitor"] {
            assert!(!settings.contains(panel_only), "{panel_only}");
        }
        assert!(!main.contains("opener:"));
        assert!(!include_str!("../Cargo.toml").contains("opener"));
        assert!(!include_str!("../../package.json").contains("opener"));
    }
}
