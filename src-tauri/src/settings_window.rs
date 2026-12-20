//! The `settings` window (SPEC-0013 §3.6): created on demand, shown after the
//! first render, destroyed on close. All window work runs on the main thread,
//! so two quick opens can't build two windows.

use std::time::Duration;

use tauri::{AppHandle, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::dock;
use crate::i18n::{Catalog, Locale};
use crate::panel::{self, HideReason};
use crate::settings::apply::SettingsState;
use crate::settings::{Settings, TextSize};

pub const LABEL: &str = "settings";
pub const SETTINGS_WIDTH: f64 = 440.0;
/// The window shows itself after this long without `settings_ready`.
const READY_FALLBACK: Duration = Duration::from_millis(1500);

/// The content height for a text size: the pt-BR layout (the longer one) in
/// its tallest state (mode C with its metric group, the mode D notch note)
/// plus a two-line error line fits with no scrollbar (SPEC-0013 AC-15,
/// SPEC-0017 AC-10). Measured in the browser preview: 630 / 725 / 845 pt
/// (SPEC-0017 §8).
pub fn height_for(size: TextSize) -> f64 {
    match size {
        TextSize::Normal => 640.0,
        TextSize::Large => 735.0,
        TextSize::Xlarge => 855.0,
    }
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

/// Whether the window exists (open, maybe minimised or still hidden).
pub fn is_open(app: &AppHandle) -> bool {
    window(app).is_some()
}

/// Posts `f` to the main thread (the commands run on Tauri's thread pool).
fn post(app: &AppHandle, what: &'static str, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || f(&handle)) {
        log::error!("settings window: could not post {what} to the main thread: {e}");
    }
}

fn bring_forward(w: &WebviewWindow) {
    for (what, result) in [
        ("unminimize", w.unminimize()),
        ("show", w.show()),
        ("focus", w.set_focus()),
    ] {
        if let Err(e) = result {
            log::error!("settings window: {what} failed: {e}");
        }
    }
}

/// Reopen and a Dock click while Settings is open bring it forward (§3.7).
/// Main thread (`RunEvent::Reopen`). Returns whether the window exists.
pub fn focus_if_open(app: &AppHandle) -> bool {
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
    let w = match build(app, view.locale, view.settings) {
        Ok(w) => w,
        Err(e) => {
            log::error!("settings window: could not be built: {e}");
            dock::hide(app);
            return;
        }
    };
    let handle = app.clone();
    w.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event {
            dock::hide(&handle);
            log::info!("settings window: closed");
        }
    });
    // A broken frontend must not leave an invisible window with a Dock icon.
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(READY_FALLBACK);
        post(&handle, "the ready fallback", |app| {
            if let Some(w) = window(app)
                && !w.is_visible().unwrap_or(false)
            {
                log::warn!("settings window: no ready signal, shown anyway");
                bring_forward(&w);
            }
        });
    });
}

fn build(app: &AppHandle, locale: Locale, settings: Settings) -> tauri::Result<WebviewWindow> {
    if app.state::<Hooks>().fail_build {
        return Err(std::io::Error::other("BREATHBAR_SETTINGS_FAIL_BUILD test hook").into());
    }
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title(title(locale))
        .inner_size(SETTINGS_WIDTH, height_for(settings.text_size))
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
        if let Some(w) = window(app)
            && !w.is_visible().unwrap_or(false)
        {
            bring_forward(&w);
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
pub fn on_settings_changed(app: &AppHandle, old: Settings, new: Settings, locale: Locale) {
    let language = old.language != new.language;
    let size = old.text_size != new.text_size;
    if !(language || size) || !is_open(app) {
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
            let target = LogicalSize::new(SETTINGS_WIDTH, height_for(new.text_size));
            if let Err(e) = w.set_size(target) {
                log::error!("settings window: set_size failed: {e}");
            }
        }
    });
}
