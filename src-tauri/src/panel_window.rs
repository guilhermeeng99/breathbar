//! The panel on Windows and Linux (SPEC-0033 §3.4): the `main` window, hidden
//! until Rust shows it, with the public functions of `panel.rs`. Window calls
//! run on the main thread; the state lock is never held during one, because a
//! window call can bring events back at once.

#[path = "panel_screen.rs"]
mod screen;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WindowEvent};

use crate::panel_click::{Clicks, Focus, Outcome, Press};
use crate::panel_geometry::INITIAL_CARD_H;
#[cfg(target_os = "linux")]
use crate::panel_geometry_desktop::{Area, window_frame};
use crate::panel_geometry_desktop::{Place, PxRect, frame, place};
pub use crate::panel_state::HideReason;
use crate::panel_state::PanelState;
use crate::sampler::{self, Msg};
use crate::start;

/// Label of the window that is the panel (tauri.conf.json).
pub const WINDOW_LABEL: &str = "main";

/// Linux drops a request for the focus while the window is not on the screen
/// yet: asked again after a normal window manager, and after a slow one.
#[cfg(target_os = "linux")]
const FOCUS_AGAIN: [std::time::Duration; 2] = [
    std::time::Duration::from_millis(100),
    std::time::Duration::from_millis(400),
];

/// How the panel is shown.
#[derive(Clone, Copy, Debug)]
enum Shown {
    /// Beside the bar with the icon.
    Beside(Place),
    /// A normal window, on a desktop that shows no icon (§3.6).
    #[cfg(target_os = "linux")]
    Window(Area),
}

impl Shown {
    fn is_window(&self) -> bool {
        !matches!(self, Shown::Beside(_))
    }
}

#[derive(Default)]
struct Panel {
    state: PanelState<Shown>,
    clicks: Clicks,
    focus: Focus,
    /// The page has told its height, so it is loaded and listens.
    measured: bool,
    /// The window has a frame and is in the task list.
    #[cfg(target_os = "linux")]
    normal: bool,
}

type SharedState = Mutex<Panel>;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WillShow {
    /// Always `None` here: the page then draws no arrow.
    arrow_x: Option<f64>,
    /// The page then looks like a window and says why (§3.6).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    no_tray: bool,
}

/// Runs `f` on the main thread: inline when already there, queued otherwise.
fn on_main(app: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || f(&handle)) {
        log::error!("panel: could not reach the main thread: {error}");
    }
}

/// `None` before `init`: the web view can send events during `setup`.
fn with_state<T>(app: &AppHandle, f: impl FnOnce(&mut Panel) -> T) -> Option<T> {
    let state = app.try_state::<SharedState>()?;
    let mut guard = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Some(f(&mut guard))
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    let window = app.get_webview_window(WINDOW_LABEL);
    if window.is_none() {
        log::error!("panel: window not found");
    }
    window
}

/// Whether the panel is open (SPEC-0009 §3.2). Takes only the panel's own
/// lock, never while the `AppState` lock is held.
pub fn is_visible(app: &AppHandle) -> bool {
    with_state(app, |p| p.state.visible).unwrap_or(false)
}

/// Called once from `setup`.
pub fn init(app: &AppHandle) -> tauri::Result<()> {
    app.manage(SharedState::default());
    let window = app
        .get_webview_window(WINDOW_LABEL)
        .ok_or(tauri::Error::WindowNotFound)?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        // Alt+F4 or the window manager: without this Tauri would destroy the
        // window and end the app.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            close(&handle);
        }
        WindowEvent::Focused(focused) => focus_changed(&handle, *focused),
        WindowEvent::ScaleFactorChanged { .. } => scale_changed(&handle),
        _ => {}
    });
    Ok(())
}

/// A click outside hides the panel, but only after it had the focus.
fn focus_changed(app: &AppHandle, focused: bool) {
    let inside = !focused && window(app).is_some_and(|w| screen::in_front(&w));
    if inside {
        log::debug!("panel: the focus moved inside the window");
    }
    let focused = focused || inside;
    let closes = with_state(app, |p| {
        let lost = p.focus.on_change(focused);
        lost && !p.state.placement.is_some_and(|shown| shown.is_window())
    });
    if closes != Some(true) {
        return;
    }
    if start::stays_open() {
        log::debug!("panel: lost the focus and stays (BREATHBAR_OPEN)");
        return;
    }
    hide(app, HideReason::ResignedKey);
}

/// The window now has another scale, and the runtime resizes it for that after
/// this event. So the frame is set again from the event loop, not from here.
fn scale_changed(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        on_main(&handle, |app| {
            #[cfg(target_os = "windows")]
            crate::tray::redraw(app);
            let open = with_state(app, |p| {
                let shown = p.state.visible.then_some(p.state.placement).flatten();
                (shown, p.state.card_h)
            });
            if let (Some((Some(shown), card_h)), Some(window)) = (open, window(app)) {
                resize(&window, &shown, card_h);
            }
        });
    });
}

/// Where the panel goes; `None` without a monitor.
fn find(app: &AppHandle, icon: Option<PxRect>) -> Option<Shown> {
    let screen::Screens { areas, primary } = screen::screens(app);
    #[cfg(target_os = "linux")]
    if !crate::tray::present() {
        let area = areas.get(primary).or_else(|| areas.first())?;
        return Some(Shown::Window(*area));
    }
    let anchor = screen::anchor(app, icon, &areas);
    place(anchor, &areas, primary).map(Shown::Beside)
}

/// Another height for an open panel: the edge next to the bar stays.
fn resize(window: &WebviewWindow, shown: &Shown, card_h: f64) {
    match shown {
        Shown::Beside(place) => {
            let frame = frame(place, card_h);
            screen::set_frame(window, frame, place.area.scale);
            screen::log_frame(window, frame);
        }
        #[cfg(target_os = "linux")]
        Shown::Window(area) => {
            // It stays open while the person changes the scale, and Linux sends
            // no event for that.
            let area = screen::area_now(window).unwrap_or(*area);
            screen::set_size(window, window_frame(&area, card_h), area.scale);
        }
    }
}

fn tell_will_show(app: &AppHandle, no_tray: bool) {
    let payload = WillShow {
        arrow_x: None,
        no_tray,
    };
    let _ = app.emit_to(WINDOW_LABEL, "panel:will-show", payload);
}

/// Shows the panel. Never hides.
pub fn show(app: &AppHandle) {
    on_main(app, |app| show_beside(app, None));
}

/// `icon` is the rectangle that a click told. Main thread.
fn show_beside(app: &AppHandle, icon: Option<PxRect>) {
    let Some(window) = window(app) else { return };
    let Some(shown) = find(app, icon) else {
        log::warn!("panel: no monitor to show the panel on");
        return;
    };
    let card_h = with_state(app, |p| p.state.card_h).unwrap_or(INITIAL_CARD_H);
    screen::wake(&window);
    tell_will_show(app, shown.is_window());
    match shown {
        Shown::Beside(place) => {
            #[cfg(target_os = "linux")]
            set_normal(app, &window, false);
            screen::set_frame(&window, frame(&place, card_h), place.area.scale);
        }
        #[cfg(target_os = "linux")]
        Shown::Window(area) => {
            set_normal(app, &window, true);
            screen::set_frame(&window, window_frame(&area, card_h), area.scale);
        }
    }
    // SPEC-0022 §3.4: the updater's panel rule (unbounded send, never blocks).
    crate::updater::notify(app, crate::updater::machine::Msg::PanelWillShow);
    with_state(app, |p| {
        // An open panel that is shown again keeps the focus it has: no new
        // event would tell so.
        if !p.state.visible {
            p.focus.on_shown();
        }
    });
    for (what, result) in [("show", window.show()), ("focus", window.set_focus())] {
        if let Err(error) = result {
            log::error!("panel: {what} failed: {error}");
        }
    }
    with_state(app, |p| p.state.mark_shown(shown));
    log::debug!("panel: shown, {shown:?}, card {card_h}");
    sampler::notify(app, Msg::PanelShown);
    let _ = app.emit_to(WINDOW_LABEL, "panel:shown", ());
    crate::privacy::refresh(app, crate::privacy::Trigger::PanelShown);
    #[cfg(target_os = "linux")]
    ask_for_focus_again(app);
}

/// Changes the window's style only when it differs: each change can redraw it.
#[cfg(target_os = "linux")]
fn set_normal(app: &AppHandle, window: &WebviewWindow, normal: bool) {
    let before = with_state(app, |p| std::mem::replace(&mut p.normal, normal));
    if before.is_some_and(|before| before != normal) {
        screen::set_style(window, normal);
    }
}

/// If this fails too, the panel stays until a click on the icon or in it.
#[cfg(target_os = "linux")]
fn ask_for_focus_again(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        for after in FOCUS_AGAIN {
            std::thread::sleep(after.saturating_sub(start.elapsed()));
            on_main(&handle, |app| {
                let waits = with_state(app, |p| p.state.visible && !p.focus.had());
                if waits == Some(true)
                    && let Some(Err(error)) = window(app).map(|w| w.set_focus())
                {
                    log::error!("panel: focus failed: {error}");
                }
            });
        }
    });
}

/// The close button or Alt+F4: hides the panel, or ends the app when nobody
/// could open the panel again.
fn close(app: &AppHandle) {
    if crate::tray::alone() {
        log::info!("panel: closed, and nothing could open it again: the app ends");
        app.exit(0);
        return;
    }
    hide(app, HideReason::Escape);
}

/// Hides the panel, unless nobody could open it again. Idempotent.
pub fn hide(app: &AppHandle, reason: HideReason) {
    if crate::tray::alone() {
        log::debug!("panel: stays open ({reason:?}), nothing could open it again");
        return;
    }
    log::debug!("panel: hide requested ({reason:?})");
    let measured = with_state(app, |p| {
        p.state
            .begin_hide(reason, Instant::now())
            .then_some(p.measured)
    });
    let Some(measured) = measured.flatten() else {
        return;
    };
    sampler::notify(app, Msg::PanelHidden);
    on_main(app, move |app| {
        if let Some(window) = window(app) {
            match window.hide() {
                Ok(()) => log::debug!("panel: hidden"),
                Err(error) => log::error!("panel: hide failed: {error}"),
            }
            // A page at rest cannot tell its first height.
            if measured {
                screen::rest(&window);
            }
        }
        let _ = app.emit_to(WINDOW_LABEL, "panel:hidden", ());
    });
}

/// A left press, release or double click on the tray icon; `icon` is its
/// rectangle, where the system tells it.
pub fn on_left(app: &AppHandle, press: Press, icon: Option<PxRect>) {
    let outcome = with_state(app, |p| {
        let (open, last) = (p.state.visible, p.state.last_resign_hide);
        p.clicks.on_left(press, open, last, Instant::now())
    });
    log::debug!("panel: {press:?} on the icon: {outcome:?}");
    match outcome {
        Some(Outcome::Show) => on_main(app, move |app| show_beside(app, icon)),
        Some(Outcome::Hide) => hide(app, HideReason::Toggle),
        Some(Outcome::Ignore) | None => {}
    }
}

/// The app was started again while it was open (FR-66). On Windows that can
/// come while the app still makes the panel's web view, which handles messages:
/// the start then opens the panel as its last step.
pub fn reopen(app: &AppHandle) {
    if with_state(app, |_| ()).is_some() {
        show(app);
    } else {
        log::debug!("panel: asked for before it was made");
        ASKED_EARLY.store(true, Ordering::Relaxed);
    }
}

static ASKED_EARLY: AtomicBool = AtomicBool::new(false);

/// Whether a second start asked for the panel before it was made.
pub fn asked_early() -> bool {
    ASKED_EARLY.load(Ordering::Relaxed)
}

/// Stores the card's height, reported by the page, and resizes an open panel.
pub fn set_card_height(app: &AppHandle, height: f64) {
    if !height.is_finite() || height <= 0.0 {
        log::warn!("panel: ignoring invalid card height {height}");
        return;
    }
    let first = with_state(app, |p| {
        p.state.card_h = height;
        !std::mem::replace(&mut p.measured, true)
    });
    on_main(app, move |app| {
        let open = with_state(app, |p| {
            p.state.visible.then_some(p.state.placement).flatten()
        });
        let (Some(open), Some(window)) = (open, window(app)) else {
            return;
        };
        match open {
            Some(shown) => {
                resize(&window, &shown, height);
                // The panel opened with the app, before the page could listen.
                if first == Some(true) {
                    tell_will_show(app, shown.is_window());
                    let _ = app.emit_to(WINDOW_LABEL, "panel:shown", ());
                }
            }
            None if first == Some(true) => screen::rest(&window),
            None => {}
        }
    });
}
