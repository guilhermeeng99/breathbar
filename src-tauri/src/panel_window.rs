//! The panel on Windows and Linux (SPEC-0033 §3.4): the `main` window, hidden
//! until Rust shows it, with the public functions of `panel.rs`. Window calls
//! run on the main thread; the state lock is never held during one, because a
//! window call can bring events back at once.

use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WindowEvent};

use crate::panel_click::Press;
use crate::panel_geometry_desktop::{Place, PxRect};
pub use crate::panel_state::HideReason;
use crate::panel_state::PanelState;
use crate::sampler::{self, Msg};

/// Label of the window that is the panel (tauri.conf.json).
pub const WINDOW_LABEL: &str = "main";

/// `None`: shown where the desktop puts it, until SPEC-0033 finds the place.
type SharedState = Mutex<PanelState<Option<Place>>>;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WillShow {
    /// Always `None` here: the page then draws no arrow.
    arrow_x: Option<f64>,
}

/// Runs `f` on the main thread: inline when already there, queued otherwise.
fn on_main(app: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || f(&handle)) {
        log::error!("panel: could not reach the main thread: {error}");
    }
}

/// `None` before `init`: the web view can send events during `setup`.
fn with_state<T>(
    app: &AppHandle,
    f: impl FnOnce(&mut PanelState<Option<Place>>) -> T,
) -> Option<T> {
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
    with_state(app, |s| s.visible).unwrap_or(false)
}

/// Called once from `setup`. A request to close the window only hides it: Tauri
/// ends the app with its last window.
// SPEC-0033 fills this: focus loss and changes of the scale factor.
pub fn init(app: &AppHandle) -> tauri::Result<()> {
    app.manage(SharedState::default());
    let window = app
        .get_webview_window(WINDOW_LABEL)
        .ok_or(tauri::Error::WindowNotFound)?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            hide(&handle, HideReason::Escape);
        }
    });
    Ok(())
}

/// Shows the panel. Never hides.
// SPEC-0033 fills this: the place, the frame, `wake`, and the normal window of
// a desktop without a tray.
pub fn show(app: &AppHandle) {
    on_main(app, |app| {
        let Some(window) = window(app) else { return };
        let _ = app.emit_to(WINDOW_LABEL, "panel:will-show", WillShow { arrow_x: None });
        // SPEC-0022 §3.4: the updater's panel rule (unbounded send, never blocks).
        crate::updater::notify(app, crate::updater::machine::Msg::PanelWillShow);
        for (what, result) in [("show", window.show()), ("focus", window.set_focus())] {
            if let Err(error) = result {
                log::error!("panel: {what} failed: {error}");
            }
        }
        with_state(app, |s| s.mark_shown(None));
        sampler::notify(app, Msg::PanelShown);
        let _ = app.emit_to(WINDOW_LABEL, "panel:shown", ());
        crate::privacy::refresh(app, crate::privacy::Trigger::PanelShown);
    });
}

/// Hides the panel. Idempotent.
// SPEC-0033 fills this: `rest`.
pub fn hide(app: &AppHandle, reason: HideReason) {
    log::debug!("panel: hide requested ({reason:?})");
    if with_state(app, |s| s.begin_hide(reason, Instant::now())) != Some(true) {
        return;
    }
    sampler::notify(app, Msg::PanelHidden);
    on_main(app, |app| {
        if let Some(Err(error)) = window(app).map(|w| w.hide()) {
            log::error!("panel: hide failed: {error}");
        }
        let _ = app.emit_to(WINDOW_LABEL, "panel:hidden", ());
    });
}

/// A left press, release or double click on the tray icon; `icon` is its
/// rectangle, where the system tells it.
// SPEC-0033 fills this: `Clicks` decides, and `icon` is the anchor.
pub fn on_left(app: &AppHandle, press: Press, _icon: Option<PxRect>) {
    if press != Press::Up {
        return;
    }
    if is_visible(app) {
        hide(app, HideReason::Toggle);
    } else {
        show(app);
    }
}

/// The app was started again while it was open (FR-66).
pub fn reopen(app: &AppHandle) {
    show(app);
}

/// Stores the card's height, reported by the page.
// SPEC-0033 fills this: the new frame of an open panel.
pub fn set_card_height(app: &AppHandle, height: f64) {
    if !height.is_finite() || height <= 0.0 {
        log::warn!("panel: ignoring invalid card height {height}");
        return;
    }
    with_state(app, |s| s.card_h = height);
}
