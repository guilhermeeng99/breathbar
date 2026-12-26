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

/// The monitor of a window that is open, as it is now.
#[cfg(target_os = "linux")]
pub fn area_now(window: &WebviewWindow) -> Option<Area> {
    let monitor = window.current_monitor().ok().flatten()?;
    Some(area_of(&monitor, text_scale()))
}

/// Whether the panel is still the window in front. WebView2 also tells of a
/// "loss" when the focus only moves between the window and the page in it, as
/// at the first show.
#[cfg(target_os = "windows")]
pub fn in_front(window: &WebviewWindow) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: takes nothing and gives a plain handle.
    window
        .hwnd()
        .is_ok_and(|w| w == unsafe { GetForegroundWindow() })
}

/// GTK tells only of a focus that left the window.
#[cfg(target_os = "linux")]
pub fn in_front(_window: &WebviewWindow) -> bool {
    false
}

/// Moves and resizes in one step: two would show the panel away from the bar.
#[cfg(target_os = "windows")]
pub fn set_frame(window: &WebviewWindow, frame: Frame, _scale: f64) {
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

/// `scale` is that of the monitor in `frame`. The window's own can be another:
/// it stands for the monitor where the window was.
#[cfg(target_os = "linux")]
pub fn set_frame(window: &WebviewWindow, frame: Frame, scale: f64) {
    set_size(window, frame, scale);
    let frame = frame.in_points(scale);
    if let Err(e) = window.set_position(tauri::LogicalPosition::new(frame.x, frame.y)) {
        log::error!("panel: could not set its place: {e}");
    }
}

/// Only the size: the user may have moved the window that replaces the panel.
#[cfg(target_os = "linux")]
pub fn set_size(window: &WebviewWindow, frame: Frame, scale: f64) {
    let frame = frame.in_points(scale);
    if let Err(e) = window.set_size(tauri::LogicalSize::new(frame.w, frame.h)) {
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
    use gtk::gdk::prelude::DisplayExtManual;
    use gtk::prelude::WidgetExt;

    match window.gtk_window() {
        Ok(gtk) if gtk.display().backend().is_wayland() => set_title_bar(&gtk, normal),
        Ok(_) => {} // the window manager draws the frame
        Err(e) => log::error!("panel: no GTK window: {e}"),
    }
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

/// On native Wayland tao gives a window without a frame an empty title bar of
/// its own, which stays when the window gets a frame. A title bar takes the
/// place of the other one here: GTK then keeps the window as it is.
#[cfg(target_os = "linux")]
fn set_title_bar(window: &impl gtk::prelude::IsA<gtk::Window>, normal: bool) {
    use gtk::prelude::{GtkWindowExt, HeaderBarExt, WidgetExt};

    if !normal {
        window.set_titlebar(Some(&gtk::EventBox::new()));
        return;
    }
    let bar = gtk::HeaderBar::new();
    // First of all: the window takes over the title of its bar.
    bar.set_title(window.title().as_deref());
    bar.set_show_close_button(true);
    bar.show();
    window.set_titlebar(Some(&bar));
}

#[cfg(all(test, target_os = "linux"))]
mod live_ci {
    use gtk::prelude::*;

    use super::*;
    use crate::test_child;

    /// No test of its own: the next one starts it, because GTK wants the first
    /// thread that uses it.
    #[test]
    #[ignore = "real computer: CI"]
    fn title_bar_child() {
        if test_child::mode().is_none() {
            return;
        }
        gtk::init().expect("a display");
        // As tao makes the panel on Wayland.
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title("a title");
        window.set_decorated(false);
        window.set_titlebar(Some(&gtk::EventBox::new()));
        window.add(&gtk::Box::new(gtk::Orientation::Vertical, 0));
        window.show_all();
        window.hide();

        set_title_bar(&window, true);
        window.set_decorated(true);
        assert!(window.is_realized(), "the page in it would be made again");
        window.show_all();
        let bar = window.titlebar().and_downcast::<gtk::HeaderBar>();
        let bar = bar.expect("a title bar");
        test_child::wait_for("height of the title bar", || {
            while gtk::events_pending() {
                gtk::main_iteration_do(false);
            }
            (bar.allocated_height() > 1).then_some(())
        });
        println!("title bar: {} px high", bar.allocated_height());
        assert!(bar.shows_close_button());
        assert_eq!(bar.title().as_deref(), Some("a title"));
        assert_eq!(window.title().as_deref(), Some("a title"));

        set_title_bar(&window, false);
        window.set_decorated(false);
        assert!(window.is_realized());
        assert!(
            window
                .titlebar()
                .is_some_and(|bar| bar.is::<gtk::EventBox>())
        );
        assert_eq!(window.title().as_deref(), Some("a title"));
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn the_title_bar_of_wayland_can_be_changed() {
        let mut child = test_child::command("panel::screen::live_ci::title_bar_child", "gtk");
        let done = child.output().expect("a child");
        println!("{}", String::from_utf8_lossy(&done.stdout));
        eprintln!("{}", String::from_utf8_lossy(&done.stderr));
        assert!(done.status.success());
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
