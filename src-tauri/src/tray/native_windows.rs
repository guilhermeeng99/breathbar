//! The Windows side of the tray icon (SPEC-0033 §3.2): what `create` and
//! `apply` need from this system. Main thread only.

use tauri::AppHandle;
use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconEvent};

use super::metric::Title;
use super::view::Glyph;
use super::{glyph, tooltip};
use crate::panel;
use crate::panel_click::Press;

/// The text field of an icon holds 128 UTF-16 units with its final zero.
const TOOLTIP_MAX: usize = 127;

/// The image for a glyph and badge. Windows has no template images.
// SPEC-0033 fills this: the colour of the taskbar and the size of the screen.
pub fn image(_app: &AppHandle, glyph: Glyph, disk_badge: bool) -> (Image<'static>, bool) {
    (glyph::image(glyph, disk_badge).0, false)
}

/// No text fits beside the icon.
pub fn set_title(_tray: &TrayIcon, _title: Option<Title>) -> bool {
    true
}

pub fn set_tooltip(tray: &TrayIcon, text: &str) -> tauri::Result<()> {
    tray.set_tooltip(Some(tooltip::fit_tooltip(text, TOOLTIP_MAX)))
}

/// Screen readers read the tooltip.
pub fn set_label(_tray: &TrayIcon, _label: String) -> bool {
    true
}

pub fn after_build(_tray: &TrayIcon) {}

// SPEC-0033 fills this: press, double click and the icon's rectangle.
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
