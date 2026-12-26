//! The Linux side of the tray icon (SPEC-0033 §3.2): what `create` and `apply`
//! need from this system. Main thread only.

use tauri::AppHandle;
use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconEvent};

use super::metric::Title;
use super::view::Glyph;
use super::{glyph, tooltip};
use crate::panel;
use crate::panel_click::Press;

/// The image for a glyph and badge. Linux has no template images.
// SPEC-0033 fills this: a grey that every bar shows.
pub fn image(_app: &AppHandle, glyph: Glyph, disk_badge: bool) -> (Image<'static>, bool) {
    (glyph::image(glyph, disk_badge).0, false)
}

/// Most desktops show no text beside the icon.
pub fn set_title(_tray: &TrayIcon, _title: Option<Title>) -> bool {
    true
}

/// The icon's title and its description.
pub fn set_tooltip(tray: &TrayIcon, text: &str) -> tauri::Result<()> {
    let (title, rest) = tooltip::split_tooltip(text);
    tray.set_title(Some(title))?;
    tray.set_tooltip(Some(rest))
}

/// Screen readers read the title.
pub fn set_label(_tray: &TrayIcon, _label: String) -> bool {
    true
}

pub fn after_build(_tray: &TrayIcon) {}

// SPEC-0033 fills this: any event also says that there is a tray.
pub fn on_event(app: &AppHandle, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        panel::on_left(app, Press::Up, None);
    }
}

#[cfg(debug_assertions)]
pub fn debug_probes(_tray: &TrayIcon) {}
