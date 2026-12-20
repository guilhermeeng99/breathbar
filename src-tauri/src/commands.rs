//! IPC commands (SPEC-0002 §3.7). Each one must also be listed in build.rs and
//! granted in capabilities/main.json.

use crate::panel::{self, HideReason};

/// Hides the panel (Esc in the panel).
#[tauri::command]
pub fn hide_panel(app: tauri::AppHandle) {
    panel::hide(&app, HideReason::Escape);
}

/// The frontend reports the card's border-box height in logical points.
#[tauri::command]
pub fn set_panel_height(app: tauri::AppHandle, height: f64) {
    panel::set_card_height(&app, height);
}

/// Quits the app (Quit button, Cmd-Q).
#[tauri::command]
pub fn quit_breathbar(app: tauri::AppHandle) {
    log::info!("quit requested from the panel");
    app.exit(0);
}
