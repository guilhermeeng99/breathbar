//! The AppKit side of the status item (SPEC-0002 §3.2, SPEC-0017 §3.4): what
//! `create` and `apply` need from this system. Main thread only.

use objc2::MainThreadMarker;
use objc2_app_kit::NSAccessibility;
use objc2_foundation::NSString;
use tauri::AppHandle;
use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconEvent};

use super::metric::Title;
use super::view::Glyph;
use super::{LOG_TARGET, TRAY_ID, glyph, title_style};
use crate::panel;
use crate::panel_geometry::Rect;

/// The image for a glyph and badge, and whether it is a template image.
pub fn image(_app: &AppHandle, glyph: Glyph, disk_badge: bool) -> (Image<'static>, bool) {
    glyph::image(glyph, disk_badge)
}

/// The title beside the icon: plain, then its colour runs.
pub fn set_title(tray: &TrayIcon, title: Option<Title>) -> bool {
    let mut ok = true;
    // Plain first: keeps tray-icon's stored title and click overlay in step.
    if let Err(e) = tray.set_title(title.as_ref().map(|t| t.text.as_str())) {
        log::error!(target: LOG_TARGET, "tray: setting the title failed: {e}");
        ok = false;
    }
    if let Some(t) = title.filter(|t| !t.runs.is_empty()) {
        ok &= style_title(tray, t);
    }
    ok
}

/// The colour runs of a title (SPEC-0017 §3.4), over the plain title just set.
fn style_title(tray: &TrayIcon, title: Title) -> bool {
    let result = tray.with_inner_tray_icon(move |inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        title_style::set_attributed_title(&button, &title);
        Some(())
    });
    let ok = matches!(result, Ok(Some(())));
    if !ok {
        log::error!(target: LOG_TARGET, "tray: could not find the button for the title style");
    }
    ok
}

pub fn set_tooltip(tray: &TrayIcon, tooltip: &str) -> tauri::Result<()> {
    tray.set_tooltip(Some(tooltip))
}

/// The accessibility label (FR-4). Runs inline when called on the main thread
/// (`apply`, `create`).
pub fn set_label(tray: &TrayIcon, label: String) -> bool {
    let result = tray.with_inner_tray_icon(move |inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        button.setAccessibilityLabel(Some(&NSString::from_str(&label)));
        Some(())
    });
    let ok = matches!(result, Ok(Some(())));
    if !ok {
        log::warn!(target: LOG_TARGET, "tray: could not set the accessibility label");
    }
    ok
}

/// Once, right after the icon is built: the title's font.
pub fn after_build(tray: &TrayIcon) {
    let font = tray.with_inner_tray_icon(|inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        title_style::set_font(&button);
        Some(())
    });
    if !matches!(font, Ok(Some(()))) {
        log::warn!(target: LOG_TARGET, "tray: could not set the title font");
    }
}

pub fn on_event(app: &AppHandle, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button,
        button_state,
        ..
    } = &event
    {
        log::debug!(target: LOG_TARGET, "tray: click {button:?} {button_state:?}");
    }
    // One physical click is one toggle: only the button-up counts.
    if let TrayIconEvent::Click {
        button,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        if button == MouseButton::Right {
            // tray-icon 0.27 highlights on right mouse-down and never clears it.
            clear_highlight(app);
        }
        panel::toggle(app);
    }
}

fn clear_highlight(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.with_inner_tray_icon(|inner| {
            let mtm = MainThreadMarker::new()?;
            inner.ns_status_item()?.button(mtm)?.highlight(false);
            Some(())
        });
    }
}

/// The status item's frame in AppKit global points, read from its button's
/// window (no scale-factor maths). `None` when it cannot be read.
pub fn icon_frame(app: &AppHandle) -> Option<Rect> {
    let tray = app.tray_by_id(TRAY_ID)?;
    tray.with_inner_tray_icon(|inner| {
        let mtm = MainThreadMarker::new()?;
        let frame = inner.ns_status_item()?.button(mtm)?.window()?.frame();
        Some(Rect::new(
            frame.origin.x,
            frame.origin.y,
            frame.size.width,
            frame.size.height,
        ))
    })
    .ok()
    .flatten()
}

/// Debug builds only (SPEC-0017 §3.4): the status button's drawn width and
/// the label VoiceOver reads, for AC-10 and AC-11.
#[cfg(debug_assertions)]
pub fn debug_probes(tray: &TrayIcon) {
    let _ = tray.with_inner_tray_icon(|inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        let w = button.frame().size.width;
        log::debug!(target: LOG_TARGET, "tray: title width {w:.1}");
        let label = NSAccessibility::accessibilityLabel(&*button)
            .map_or_else(|| "<none>".to_owned(), |l| l.to_string());
        log::debug!(target: LOG_TARGET, "tray: a11y label {label}");
        Some(())
    });
}
