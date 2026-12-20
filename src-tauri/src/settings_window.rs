//! The `settings` window (SPEC-0013 §3.6): created on demand, shown after the
//! first render, destroyed on close. All window work runs on the main thread,
//! so two quick opens can't build two windows.

use tauri::{AppHandle, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::app_windows::{self, bring_forward, post};
use crate::dock;
use crate::i18n::{Catalog, Locale};
use crate::notify;
use crate::panel::{self, HideReason};
use crate::settings::apply::SettingsState;
use crate::settings::{Settings, TextSize};

pub const LABEL: &str = "settings";
pub const SETTINGS_WIDTH: f64 = 440.0;

/// The content height for a text size: the pt-BR layout (the longer one) in
/// its tallest state (mode C with its metric group, the mode D notch note,
/// the notifications group with 3 muted apps, the "Início de sessão" approval
/// note and button, SPEC-0019's "Armazenamento" fieldset with its one-line
/// notes, SPEC-0022's "Atualizações" in `ready` with its install error,
/// "Sobre") plus a two-line error line fits with no scrollbar (SPEC-0013
/// AC-15, SPEC-0017 AC-10, SPEC-0015 §3.8, SPEC-0016 AC-19, SPEC-0019 AC-20,
/// SPEC-0022 §3.7). Measured in the browser preview at 440 pt with a one-line
/// error: 1261 / 1563 / 1815 pt (SPEC-0016 §8, merge with SPEC-0015 and
/// SPEC-0019), plus one more line, plus the "Atualizações" group and its gap
/// (207 / 261 / 317 pt, SPEC-0022 §8). Taller than most work areas:
/// `fitted_height` clamps it and the content scrolls (on a 1440x900 screen
/// with the Dock every size clamps to 772 pt).
pub fn height_for(size: TextSize) -> f64 {
    match size {
        TextSize::Normal => 1500.0,
        TextSize::Large => 1860.0,
        TextSize::Xlarge => 2170.0,
    }
}

/// The title bar's height in pt (macOS 26 standard window).
const TITLEBAR: f64 = 28.0;
/// The content never shrinks below this, even on a tiny work area.
const MIN_HEIGHT: f64 = 360.0;

/// `height_for(size)` clamped so the whole window (content plus title bar)
/// fits in `work_area` (the monitor's visible height in pt, without the menu
/// bar and the Dock). On a short screen the content's scroll container takes
/// over; the window is not resizable, so AppKit would otherwise leave its
/// bottom off-screen (code review fix, SPEC-0017 §8).
pub fn fitted_height(size: TextSize, work_area: Option<f64>) -> f64 {
    fit(height_for(size), work_area)
}

/// `wanted` clamped to `work_area` as `fitted_height` does (shared with the
/// onboarding window).
pub fn fit(wanted: f64, work_area: Option<f64>) -> f64 {
    match work_area {
        Some(h) if h.is_finite() && h > 0.0 => wanted.min(h - TITLEBAR).max(MIN_HEIGHT),
        _ => wanted,
    }
}

/// The visible height of `monitor` in logical pt.
pub fn work_area_height(monitor: Option<tauri::Monitor>) -> Option<f64> {
    let m = monitor?;
    Some(f64::from(m.work_area().size.height) / m.scale_factor())
}

fn title(locale: Locale) -> String {
    Catalog::embedded().t(locale, "settings.window.title", &[])
}

/// Debug-only test hooks (§3.6), read once in `setup`; release builds have
/// both off.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hooks {
    /// `BREATHBAR_SETTINGS_NO_READY=1`: `settings_ready` is ignored.
    pub no_ready: bool,
    /// `BREATHBAR_SETTINGS_FAIL_BUILD=1`: building the window fails.
    pub fail_build: bool,
}

impl Hooks {
    pub fn from_env() -> Self {
        #[cfg(debug_assertions)]
        {
            let on = |name: &str| std::env::var(name).is_ok_and(|v| v == "1");
            let hooks = Hooks {
                no_ready: on("BREATHBAR_SETTINGS_NO_READY"),
                fail_build: on("BREATHBAR_SETTINGS_FAIL_BUILD"),
            };
            if hooks.no_ready || hooks.fail_build {
                log::warn!("settings window: test hooks {hooks:?}");
            }
            hooks
        }
        #[cfg(not(debug_assertions))]
        Hooks::default()
    }
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Brings the Settings window forward if it exists (the gear while it is
/// open). Reopen goes through `app_windows::focus_first_open`.
fn focus_if_open(app: &AppHandle) -> bool {
    let Some(w) = window(app) else {
        return false;
    };
    log::debug!("settings window: focus existing");
    bring_forward(&w);
    true
}

/// `open_settings` (gear, Cmd-,).
pub fn open(app: &AppHandle) {
    post(app, "open", open_on_main);
}

fn open_on_main(app: &AppHandle) {
    panel::hide(app, HideReason::OpenSettings);
    if focus_if_open(app) {
        return;
    }
    dock::show(app);
    let view = app.state::<SettingsState>().view();
    let w = match build(app, view.locale, view.settings.text_size) {
        Ok(w) => w,
        Err(e) => {
            log::error!("settings window: could not be built: {e}");
            dock::release(app, LABEL, false);
            return;
        }
    };
    let handle = app.clone();
    w.on_window_event(move |event| {
        // SPEC-0015 §3.6: Breathbar is the active app while Settings is focused.
        notify::focus::on_window_event(LABEL, event);
        if let tauri::WindowEvent::Destroyed = event {
            dock::release(&handle, LABEL, false);
            log::info!("settings window: closed");
        }
    });
    app_windows::arm_ready_fallback(app, LABEL);
}

fn build(app: &AppHandle, locale: Locale, text_size: TextSize) -> tauri::Result<WebviewWindow> {
    if app.state::<Hooks>().fail_build {
        return Err(std::io::Error::other("BREATHBAR_SETTINGS_FAIL_BUILD test hook").into());
    }
    // `center()` places the window on the main screen.
    let work_area = work_area_height(app.primary_monitor().ok().flatten());
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title(title(locale))
        .inner_size(SETTINGS_WIDTH, fitted_height(text_size, work_area))
        .resizable(false)
        .maximizable(false)
        .minimizable(true)
        .center()
        // Shown by `settings_ready`, after the first render: no white flash.
        .visible(false)
        // Follows the system (FR-63).
        .theme(None)
        .build()
}

/// `settings_ready`: the first render is done; show and focus.
pub fn ready(app: &AppHandle) {
    if app.state::<Hooks>().no_ready {
        log::debug!("settings window: ready ignored (test hook)");
        return;
    }
    post(app, "ready", |app| {
        if app_windows::show_if_hidden(app, LABEL) {
            log::info!("settings window: opened");
        }
    });
}

/// `close_settings` (Cmd-W): destroys the window and its WebView (NFR-1).
pub fn close(app: &AppHandle) {
    post(app, "close", |app| {
        if let Some(w) = window(app)
            && let Err(e) = w.close()
        {
            log::error!("settings window: close failed: {e}");
        }
    });
}

/// Steps 6–7 of SPEC-0013 §3.3: title in the new language, height for the
/// new text size.
pub fn on_settings_changed(app: &AppHandle, old: &Settings, new: &Settings, locale: Locale) {
    let language = old.language != new.language;
    let size = old.text_size != new.text_size;
    let new_size = new.text_size;
    if !(language || size) || window(app).is_none() {
        return;
    }
    post(app, "a settings change", move |app| {
        let Some(w) = window(app) else {
            return;
        };
        if language && let Err(e) = w.set_title(&title(locale)) {
            log::error!("settings window: set_title failed: {e}");
        }
        if size {
            let work_area = work_area_height(w.current_monitor().ok().flatten());
            let height = fitted_height(new_size, work_area);
            let target = LogicalSize::new(SETTINGS_WIDTH, height);
            if let Err(e) = w.set_size(target) {
                log::error!("settings window: set_size failed: {e}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tall_screens_get_the_full_height() {
        for size in [TextSize::Normal, TextSize::Large, TextSize::Xlarge] {
            assert_eq!(fitted_height(size, Some(3_000.0)), height_for(size));
            assert_eq!(fitted_height(size, None), height_for(size));
        }
    }

    #[test]
    fn the_window_fits_a_1440x900_screen_with_the_dock() {
        // 900 pt minus the menu bar (~24) and a shown Dock (~76).
        let work_area = 800.0;
        for size in [TextSize::Normal, TextSize::Large, TextSize::Xlarge] {
            let h = fitted_height(size, Some(work_area));
            assert!(h + TITLEBAR <= work_area, "{size:?}: {h}");
        }
        assert_eq!(fitted_height(TextSize::Xlarge, Some(work_area)), 772.0);
        assert_eq!(fitted_height(TextSize::Normal, Some(work_area)), 772.0);
    }

    #[test]
    fn a_tiny_or_bogus_work_area_keeps_a_usable_height() {
        assert_eq!(fitted_height(TextSize::Xlarge, Some(200.0)), MIN_HEIGHT);
        assert_eq!(fitted_height(TextSize::Large, Some(0.0)), 1860.0);
        assert_eq!(fitted_height(TextSize::Large, Some(f64::NAN)), 1860.0);
    }
}
