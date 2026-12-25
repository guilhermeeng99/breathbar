//! The icon's menu on Windows and Linux (SPEC-0033 §3.2). macOS has none.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Wry};

use super::MENU_KEYS;
use crate::i18n::{Catalog, Locale};
use crate::{panel, settings_window};

const OPEN: &str = "open";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

pub fn build(app: &AppHandle, locale: Locale) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, key: &str| {
        let text = Catalog::embedded().t(locale, key, &[]);
        MenuItem::with_id(app, id, text, true, None::<&str>)
    };
    let [open, settings, quit] = MENU_KEYS;
    Menu::with_items(
        app,
        &[
            &item(OPEN, open)?,
            &item(SETTINGS, settings)?,
            &PredefinedMenuItem::separator(app)?,
            &item(QUIT, quit)?,
        ],
    )
}

/// `id` is the item's. "Open" always opens: on GNOME the menu is the only way
/// with one click.
pub fn on_event(app: &AppHandle, id: &str) {
    #[cfg(target_os = "linux")]
    super::host_linux::seen();
    match id {
        OPEN => panel::show(app),
        SETTINGS => settings_window::open(app),
        QUIT => {
            log::info!("quit requested");
            app.exit(0);
        }
        _ => log::warn!("tray: unknown menu item {id}"),
    }
}
