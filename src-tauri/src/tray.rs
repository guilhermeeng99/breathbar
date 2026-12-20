//! The status item (SPEC-0002 §3.2): template glyph, tooltip, accessibility
//! label, and clicks that toggle the panel. There is no menu.

use objc2::MainThreadMarker;
use objc2_app_kit::NSAccessibility;
use objc2_foundation::NSString;
use tauri::AppHandle;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::panel;
use crate::panel_geometry::Rect;

pub const TRAY_ID: &str = "main";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(tauri::include_image!("icons/tray/tray-template.png"))
        .tooltip("Breathbar")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| on_event(tray.app_handle(), event))
        .build(app)?;
    set_accessibility_label(&tray, "Breathbar");
    Ok(())
}

fn on_event(app: &AppHandle, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button,
        button_state,
        ..
    } = &event
    {
        log::debug!("tray: click {button:?} {button_state:?}");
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

fn set_accessibility_label(tray: &TrayIcon, label: &'static str) {
    let result = tray.with_inner_tray_icon(move |inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        button.setAccessibilityLabel(Some(&NSString::from_str(label)));
        Some(())
    });
    if !matches!(result, Ok(Some(()))) {
        log::warn!("tray: could not set the accessibility label");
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
