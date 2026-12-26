//! What the normal windows share (SPEC-0013 §3.6–3.7): the Settings window
//! (the only one since the onboarding window was removed) brings a Dock icon,
//! keeps the panel from hiding the app, and takes Reopen. Main thread unless
//! noted.

use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow};

/// The normal windows, in focus order.
pub const LABELS: [&str; 1] = ["settings"];

/// A window shows itself after this long without its ready signal.
const READY_FALLBACK: Duration = Duration::from_millis(1500);

#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Regular,
    Accessory,
}

/// The labels of the normal windows that exist (open, maybe still hidden).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // for the Dock
pub fn open_labels(app: &AppHandle) -> Vec<&'static str> {
    LABELS
        .into_iter()
        .filter(|l| app.get_webview_window(l).is_some())
        .collect()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn any_open(app: &AppHandle) -> bool {
    !open_labels(app).is_empty()
}

/// PURE. The Dock stays while another normal window remains.
#[cfg(any(test, target_os = "macos"))]
pub fn policy_after_close(open: &[&str], closing: &str) -> Policy {
    if open.iter().any(|l| *l != closing) {
        Policy::Regular
    } else {
        Policy::Accessory
    }
}

pub fn bring_forward(w: &WebviewWindow) {
    for (what, result) in [
        ("unminimize", w.unminimize()),
        ("show", w.show()),
        ("focus", w.set_focus()),
    ] {
        if let Err(e) = result {
            log::error!("{} window: {what} failed: {e}", w.label());
        }
    }
}

/// Reopen with a normal window open brings the first one forward (FR-66).
pub fn focus_first_open(app: &AppHandle) -> bool {
    let Some(w) = LABELS.into_iter().find_map(|l| app.get_webview_window(l)) else {
        return false;
    };
    log::debug!("{} window: focus existing", w.label());
    bring_forward(&w);
    true
}

/// Posts `f` to the main thread (commands run on Tauri's thread pool).
pub fn post(app: &AppHandle, what: &'static str, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || f(&handle)) {
        log::error!("windows: could not post {what} to the main thread: {e}");
    }
}

/// Shows `label` if it still exists and is hidden. Returns whether it did.
pub fn show_if_hidden(app: &AppHandle, label: &str) -> bool {
    match app.get_webview_window(label) {
        Some(w) if !w.is_visible().unwrap_or(false) => {
            bring_forward(&w);
            true
        }
        _ => false,
    }
}

/// A broken frontend must not leave an invisible window with a Dock icon.
/// Any thread.
pub fn arm_ready_fallback(app: &AppHandle, label: &'static str) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(READY_FALLBACK);
        post(&handle, "the ready fallback", move |app| {
            if show_if_hidden(app, label) {
                log::warn!("{label} window: no ready signal, shown anyway");
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Dock stays while another normal window is open, and goes when
    /// the last one closes.
    #[test]
    fn the_dock_stays_while_another_window_is_open() {
        let both = ["other", "settings"];
        assert_eq!(policy_after_close(&both, "settings"), Policy::Regular);
        assert_eq!(policy_after_close(&both, "other"), Policy::Regular);
        assert_eq!(
            policy_after_close(&["settings"], "settings"),
            Policy::Accessory
        );
        assert_eq!(policy_after_close(&[], "settings"), Policy::Accessory);
    }

    /// The first-launch onboarding window was removed (owner, 2026-12-21):
    /// Settings is the only normal window.
    #[test]
    fn settings_is_the_only_normal_window() {
        assert_eq!(LABELS, ["settings"]);
        // Neither its commands nor its capability are left behind.
        let build = include_str!("../build.rs");
        for command in ["onboarding_ready", "finish_onboarding"] {
            assert!(!build.contains(command), "{command}");
        }
        for capability in [
            include_str!("../capabilities/main.json"),
            include_str!("../capabilities/settings.json"),
        ] {
            assert!(!capability.contains("onboarding"));
        }
    }
}
