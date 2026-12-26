//! The Windows side of the tray icon (SPEC-0033 §3.2): what `create` and
//! `apply` need from this system. Main thread only, except `theme_changed`.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconEvent};
use tauri::{AppHandle, Rect};

use super::metric::Title;
use super::view::Glyph;
use super::{glyph, pixels, tooltip};
use crate::panel;
use crate::panel_click::Press;
use crate::panel_geometry_desktop::PxRect;

/// The text field of an icon holds 128 UTF-16 units with its final zero.
const TOOLTIP_MAX: usize = 127;
const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Whether the last icon was drawn for a light taskbar.
static DRAWN_FOR_LIGHT: AtomicBool = AtomicBool::new(false);

/// The colour of the taskbar, not of the apps. A computer where nobody chose
/// one has no value, and Windows then draws the taskbar dark.
fn taskbar_is_light() -> bool {
    windows_registry::CURRENT_USER
        .open(THEME)
        .and_then(|key| key.get_u32("SystemUsesLightTheme"))
        .is_ok_and(|light| light != 0)
}

/// Whether the icon has the wrong colour now. Asked at each sampler tick, so
/// that no timer and no window message is needed. Any thread.
pub fn theme_changed() -> bool {
    taskbar_is_light() != DRAWN_FOR_LIGHT.load(Ordering::Relaxed)
}

/// The image for a glyph and badge, in the colour that the taskbar needs and
/// the size that the main monitor shows. Windows has no template images.
pub fn image(app: &AppHandle, glyph: Glyph, disk_badge: bool) -> (Image<'static>, bool) {
    let (image, template) = glyph::image(glyph, disk_badge);
    let light = taskbar_is_light();
    DRAWN_FOR_LIGHT.store(light, Ordering::Relaxed);
    let colour = if light { pixels::BLACK } else { pixels::WHITE };
    let rgba = if template {
        pixels::tint(image.rgba(), colour)
    } else {
        image.rgba().to_vec()
    };
    let scale = app
        .primary_monitor()
        .ok()
        .flatten()
        .map_or(1.0, |m| m.scale_factor());
    let side = pixels::icon_side(scale, image.width());
    let rgba = pixels::shrink(&rgba, image.width(), side);
    (Image::new_owned(rgba, side, side), false)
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

/// Already in physical pixels, so the scale of the conversion does not matter.
fn px_rect(rect: Rect) -> PxRect {
    let at = rect.position.to_physical::<f64>(1.0);
    let size = rect.size.to_physical::<f64>(1.0);
    PxRect {
        x: at.x,
        y: at.y,
        w: size.width,
        h: size.height,
    }
}

/// Where the icon is now, for an opening without a click on it.
pub fn icon_rect(app: &AppHandle) -> Option<PxRect> {
    match app.tray_by_id(super::TRAY_ID)?.rect() {
        Ok(rect) => rect.map(px_rect),
        Err(e) => {
            log::debug!("tray: no rectangle of the icon: {e}");
            None
        }
    }
}

/// Only the left button; the right one opens the menu, which `tray-icon` does.
pub fn on_event(app: &AppHandle, event: TrayIconEvent) {
    let (press, rect) = match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state,
            rect,
            ..
        } => match button_state {
            MouseButtonState::Down => (Press::Down, rect),
            MouseButtonState::Up => (Press::Up, rect),
        },
        TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            rect,
            ..
        } => (Press::Double, rect),
        _ => return,
    };
    panel::on_left(app, press, Some(px_rect(rect)));
}

#[cfg(debug_assertions)]
pub fn debug_probes(_tray: &TrayIcon) {}

#[cfg(test)]
mod live_ci {
    use super::*;

    /// The second source is `reg.exe`, which prints `0x1` for a light taskbar.
    #[test]
    #[ignore = "real computer: CI"]
    fn the_colour_of_the_taskbar_is_read() {
        let query = std::process::Command::new("reg")
            .args([
                "query",
                &format!(r"HKCU\{THEME}"),
                "/v",
                "SystemUsesLightTheme",
            ])
            .output()
            .expect("reg.exe starts");
        let text = String::from_utf8_lossy(&query.stdout);
        let light = text.split_whitespace().last() == Some("0x1");
        println!(
            "taskbar: light {light}, value present {}",
            query.status.success()
        );
        assert_eq!(taskbar_is_light(), light);
        // Nothing was drawn in this test, so "changed" is the colour itself.
        assert_eq!(theme_changed(), light);
    }
}
