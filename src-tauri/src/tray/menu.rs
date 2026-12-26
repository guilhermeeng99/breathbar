//! The icon's menu on Windows and Linux (SPEC-0033 §3.2). macOS has none.

use tauri::menu::Menu;
use tauri::{AppHandle, Wry};

use crate::i18n::Locale;

// SPEC-0033 fills this: open, settings, a separator, quit (`MENU_KEYS`).
pub fn build(app: &AppHandle, _locale: Locale) -> tauri::Result<Menu<Wry>> {
    Menu::new(app)
}

/// `id` is the item's.
// SPEC-0033 fills this.
pub fn on_event(_app: &AppHandle, id: &str) {
    log::debug!("tray: menu {id}");
}
