//! What the panel asks the system and tells it on Windows and Linux (SPEC-0033
//! §3.4, §3.5): the monitors, where the icon is, and the window's frame. The
//! rules are in `panel_geometry_desktop`. Main thread only.

use tauri::{AppHandle, Monitor, WebviewWindow};

#[cfg(target_os = "linux")]
use crate::panel_geometry_desktop::pointer_anchor;
use crate::panel_geometry_desktop::{Area, Frame, PxRect};

/// The monitors, and which of them is the main one.
pub struct Screens {
    pub areas: Vec<Area>,
    pub primary: usize,
}

pub fn screens(app: &AppHandle) -> Screens {
    let monitors = app.available_monitors().unwrap_or_else(|e| {
        log::error!("panel: could not list the monitors: {e}");
        Vec::new()
    });
    let main = app.primary_monitor().ok().flatten();
    let primary = main
        .and_then(|main| {
            monitors
                .iter()
                .position(|m| m.position() == main.position() && m.size() == main.size())
        })
        .unwrap_or(0);
    let text = text_scale();
    Screens {
        areas: monitors.iter().map(|m| area_of(m, text)).collect(),
        primary,
    }
}

fn area_of(monitor: &Monitor, text_scale: f64) -> Area {
    let (at, size) = (monitor.position(), monitor.size());
    let work = monitor.work_area();
    Area {
        monitor: PxRect {
            x: at.x.into(),
            y: at.y.into(),
            w: size.width.into(),
            h: size.height.into(),
        },
        work: PxRect {
            x: work.position.x.into(),
            y: work.position.y.into(),
            w: work.size.width.into(),
            h: work.size.height.into(),
        },
        scale: monitor.scale_factor() * text_scale,
    }
}

/// "Text size" in the accessibility settings of Windows, 1 to 2.25. WebView2
/// counts it into the size of a page's pixel, so the panel must grow with it.
#[cfg(target_os = "windows")]
fn text_scale() -> f64 {
    use windows::UI::ViewManagement::UISettings;
    match UISettings::new().and_then(|s| s.TextScaleFactor()) {
        Ok(scale) if (1.0..=2.25).contains(&scale) => scale,
        Ok(scale) => {
            log::warn!("panel: ignoring a text size of {scale}");
            1.0
        }
        Err(e) => {
            log::warn!("panel: could not read the text size: {e}");
            1.0
        }
    }
}

#[cfg(target_os = "linux")]
fn text_scale() -> f64 {
    1.0
}

/// Where the icon is: the rectangle of the click, or what Windows says now.
#[cfg(target_os = "windows")]
pub fn anchor(app: &AppHandle, clicked: Option<PxRect>, _areas: &[Area]) -> Option<PxRect> {
    clicked
        .filter(|r| r.w > 0.0 && r.h > 0.0)
        .or_else(|| crate::tray::native::icon_rect(app))
}

/// Linux tells no app where its icon is; after a click the pointer is on it.
#[cfg(target_os = "linux")]
pub fn anchor(app: &AppHandle, _clicked: Option<PxRect>, areas: &[Area]) -> Option<PxRect> {
    match app.cursor_position() {
        Ok(p) => pointer_anchor((p.x, p.y), areas),
        Err(e) => {
            log::debug!("panel: no pointer position: {e}");
            None
        }
    }
}

/// Moves and resizes in one step: two would show the panel away from the bar.
#[cfg(target_os = "windows")]
pub fn set_frame(window: &WebviewWindow, frame: Frame) {
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

    let hwnd = match window.hwnd() {
        Ok(hwnd) => hwnd,
        Err(e) => return log::error!("panel: no window handle: {e}"),
    };
    let put = || {
        let Frame { x, y, w, h } = frame;
        // SAFETY: `hwnd` is the panel's window, which lives as long as the app,
        // and this is the thread that made it.
        let done = unsafe { SetWindowPos(hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER) };
        if let Err(e) = done {
            log::error!("panel: could not set its frame: {e}");
        }
    };
    let scale = |w: &WebviewWindow| w.scale_factor().unwrap_or(1.0);
    let before = scale(window);
    put();
    // A move to a monitor with another scale makes Windows resize the window
    // while it moves, so the size has to be set again.
    if (scale(window) - before).abs() > f64::EPSILON {
        put();
    }
}

#[cfg(target_os = "linux")]
pub fn set_frame(window: &WebviewWindow, frame: Frame) {
    set_size(window, frame);
    let at = tauri::PhysicalPosition::new(frame.x, frame.y);
    if let Err(e) = window.set_position(at) {
        log::error!("panel: could not set its place: {e}");
    }
}

/// Only the size: the user may have moved the window that replaces the panel.
#[cfg(target_os = "linux")]
pub fn set_size(window: &WebviewWindow, frame: Frame) {
    let size = tauri::PhysicalSize::new(frame.w, frame.h);
    if let Err(e) = window.set_size(size) {
        log::error!("panel: could not set its size: {e}");
    }
}

/// What the system made of the frame: the only place where a wrong scale shows.
pub fn log_frame(window: &WebviewWindow, asked: Frame) {
    if log::log_enabled!(log::Level::Debug) {
        log::debug!(
            "panel: asked for {asked:?}, has {:?} at {:?}, scale {:?}",
            window.outer_size(),
            window.outer_position(),
            window.scale_factor()
        );
    }
}

/// A hidden panel draws nothing: WebView2 then needs less processor time and
/// memory. It still runs scripts, so events reach the page.
#[cfg(target_os = "windows")]
pub fn rest(window: &WebviewWindow) {
    if let Err(e) = AsRef::<tauri::Webview>::as_ref(window).hide() {
        log::error!("panel: could not put the page to rest: {e}");
    }
}

#[cfg(target_os = "windows")]
pub fn wake(window: &WebviewWindow) {
    if let Err(e) = AsRef::<tauri::Webview>::as_ref(window).show() {
        log::error!("panel: could not wake the page: {e}");
    }
}

/// WebKitGTK stops drawing by itself when its window is hidden.
#[cfg(target_os = "linux")]
pub fn rest(_window: &WebviewWindow) {}

#[cfg(target_os = "linux")]
pub fn wake(_window: &WebviewWindow) {}

/// The panel, or a normal window with a frame, in the task list, that other
/// windows can cover (§3.6).
#[cfg(target_os = "linux")]
pub fn set_style(window: &WebviewWindow, normal: bool) {
    for (what, result) in [
        ("frame", window.set_decorations(normal)),
        ("task list", window.set_skip_taskbar(!normal)),
        ("order", window.set_always_on_top(!normal)),
    ] {
        if let Err(e) = result {
            log::error!("panel: could not change its {what}: {e}");
        }
    }
}

#[cfg(all(test, target_os = "windows"))]
mod live_ci {
    use super::*;

    /// `UISettings` works without a window, and gives what the settings store.
    #[test]
    #[ignore = "real computer: CI"]
    fn the_text_size_is_the_one_of_the_settings() {
        let stored = windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Accessibility")
            .and_then(|key| key.get_u32("TextScaleFactor"))
            .map_or(1.0, |percent| f64::from(percent) / 100.0);
        let answer =
            windows::UI::ViewManagement::UISettings::new().and_then(|s| s.TextScaleFactor());
        println!("text size: {answer:?}, stored {stored}");
        assert_eq!(answer.ok(), Some(stored));
        assert_eq!(text_scale(), stored);
    }
}
