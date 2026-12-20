//! The Dock icon while Settings is open (FR-1, SPEC-0013 §3.6): the
//! activation policy goes Regular while the window exists and back to
//! Accessory when it closes. Main thread only.

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use tauri::{ActivationPolicy, AppHandle};

use crate::panel;

/// Dock icon and a Cmd-Tab entry.
pub fn show(app: &AppHandle) {
    match app.set_activation_policy(ActivationPolicy::Regular) {
        Ok(()) => log::info!("dock: Regular"),
        Err(e) => log::error!("dock: could not become Regular: {e}"),
    }
}

/// Menu bar–only again. An accessory app with no window would keep keyboard
/// focus, so the app is hidden (like `panel::hide`) to give activation back to
/// the app the user came from, unless the panel is showing.
pub fn hide(app: &AppHandle) {
    match app.set_activation_policy(ActivationPolicy::Accessory) {
        Ok(()) => log::info!("dock: Accessory"),
        Err(e) => log::error!("dock: could not become Accessory: {e}"),
    }
    let Some(mtm) = MainThreadMarker::new() else {
        log::error!("dock: hide called off the main thread");
        return;
    };
    let ns_app = NSApplication::sharedApplication(mtm);
    if ns_app.isActive() && !panel::is_visible(app) {
        ns_app.hide(None);
    }
}
