//! Activation policy switching for the Settings window (FR-1, SPEC-0013 §3.6):
//! Regular while a normal window exists, back to Accessory when the last one
//! closes. Main thread only.

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use tauri::{ActivationPolicy, AppHandle};

use crate::app_windows::{self, Policy, policy_after_close};
use crate::panel;

/// Dock icon and a Cmd-Tab entry. Idempotent.
pub fn show(app: &AppHandle) {
    match app.set_activation_policy(ActivationPolicy::Regular) {
        Ok(()) => log::info!("dock: Regular"),
        Err(e) => log::error!("dock: could not become Regular: {e}"),
    }
}

/// PURE. An accessory app with no window would keep keyboard focus, so it
/// hides to give activation back to the app the user came from, unless the
/// panel is showing (`NSApp.hide` would let the previous app take key status
/// and close the panel).
pub fn should_hide_app(active: bool, panel_visible: bool) -> bool {
    active && !panel_visible
}

/// The window `closing` is gone: menu bar–only again, unless another normal
/// window remains.
pub fn release(app: &AppHandle, closing: &str) {
    let open = app_windows::open_labels(app);
    if policy_after_close(&open, closing) == Policy::Regular {
        let other = open.iter().find(|l| **l != closing).copied().unwrap_or("?");
        log::debug!("dock: kept Regular ({other} open)");
        return;
    }
    match app.set_activation_policy(ActivationPolicy::Accessory) {
        Ok(()) => log::info!("dock: Accessory"),
        Err(e) => log::error!("dock: could not become Accessory: {e}"),
    }
    let Some(mtm) = MainThreadMarker::new() else {
        log::error!("dock: release called off the main thread");
        return;
    };
    let ns_app = NSApplication::sharedApplication(mtm);
    if should_hide_app(ns_app.isActive(), panel::is_visible(app)) {
        ns_app.hide(None);
    }
}

#[cfg(test)]
mod tests {
    use super::should_hide_app;

    /// SPEC-0013 §3.6.
    #[test]
    fn hide_the_app_only_when_active_with_no_panel() {
        for active in [false, true] {
            for visible in [false, true] {
                assert_eq!(should_hide_app(active, visible), active && !visible);
            }
        }
        assert!(should_hide_app(true, false));
        assert!(!should_hide_app(true, true), "the panel is showing");
    }
}
