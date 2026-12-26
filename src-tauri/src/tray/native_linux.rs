//! The Linux side of the tray icon (SPEC-0033 §3.2): what `create` and `apply`
//! need from this system. Main thread only.

use tauri::AppHandle;
use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconEvent};

use super::metric::Title;
use super::view::Glyph;
use super::{glyph, host_linux, pixels, tooltip};
use crate::panel;
use crate::panel_click::Press;

/// The image for a glyph and badge. Linux has no template images, and tells no
/// app the colour of its bar.
pub fn image(_app: &AppHandle, glyph: Glyph, disk_badge: bool) -> (Image<'static>, bool) {
    let (image, template) = glyph::image(glyph, disk_badge);
    if !template {
        return (image, false);
    }
    let grey = pixels::tint(image.rgba(), pixels::GREY);
    let (width, height) = (image.width(), image.height());
    (Image::new_owned(grey, width, height), false)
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

/// Linux sends only the release, with a pointer position. A desktop chooses
/// what counts as that click: GNOME's extension takes a double click.
pub fn on_event(app: &AppHandle, event: TrayIconEvent) {
    host_linux::seen();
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
