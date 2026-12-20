//! IPC commands (SPEC-0002 §3.7). Each one must also be listed in build.rs and
//! granted in capabilities/main.json.

use crate::i18n::{I18n, Locale};
use crate::panel::{self, HideReason};
use crate::panel_dto::PanelSnapshot;
use crate::panel_feed;
use crate::state::SharedAppState;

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

/// The launch locale picked by Rust (SPEC-0006 §3.9), so the panel and the
/// tooltip always use the same language. Serialises as "pt-BR" or "en".
#[tauri::command]
pub fn get_locale(i18n: tauri::State<'_, I18n>) -> Locale {
    log::debug!("ipc: get_locale -> {:?}", i18n.locale);
    i18n.locale
}

/// The panel's data (SPEC-0009 §3.2), fetched on `panel:will-show`. `None`
/// until the first health report exists.
#[tauri::command]
pub fn get_snapshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedAppState>,
) -> Option<PanelSnapshot> {
    let snapshot = panel_feed::get_snapshot(&app, &state);
    log::debug!(
        "ipc: get_snapshot -> {}",
        snapshot
            .as_ref()
            .map_or("none".to_owned(), |s| format!("seq={}", s.seq))
    );
    snapshot
}
