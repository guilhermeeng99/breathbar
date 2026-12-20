//! The first-launch onboarding window (FR-64, SPEC-0016 §3.8): one screen,
//! built at the end of `setup` while `settings.onboarded` is false, shown
//! after the first render, destroyed on close. Closing it in any way marks it
//! seen; "Começar" also opens the panel under the menu bar icon.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::app_windows::{self, post};
use crate::i18n::{Catalog, Locale};
use crate::settings::apply::{self, SettingsState};
use crate::settings::{Settings, TextSize};
use crate::settings_window::{fit, work_area_height};
use crate::{dock, panel};

pub const LABEL: &str = "onboarding";
pub const ONBOARDING_WIDTH: f64 = 480.0;

/// Every catalog key Rust uses from `onboarding.*` (SPEC-0006's key test).
#[cfg(test)]
pub const KEYS: &[&str] = &["onboarding.title"];

/// The content height for a text size: the scrolling content plus the
/// "Get started" footer, measured in the dev preview at 480 pt with the
/// switch off (max of pt-BR and English; Chromium and WKWebView agree):
/// 613 / 731 / 940 pt (SPEC-0016 §8), plus `HEIGHT_MARGIN`. The margin covers
/// the gap the owner's Mac check found (2026-12-20: at 610 pt the button was
/// cut by ~10 pt and lost its bottom padding). `settings_window::fit` clamps it
/// to the work area; the content scrolls beyond that and the footer stays.
pub fn height_for(size: TextSize) -> f64 {
    match size {
        TextSize::Normal => 665.0,
        TextSize::Large => 780.0,
        TextSize::Xlarge => 990.0,
    }
}

/// Room above the measured content, in pt (see `height_for`).
#[cfg(test)]
const HEIGHT_MARGIN: f64 = 48.0;

/// The measured content heights (§8), per text size.
#[cfg(test)]
const MEASURED: [(TextSize, f64); 3] = [
    (TextSize::Normal, 613.0),
    (TextSize::Large, 731.0),
    (TextSize::Xlarge, 940.0),
];

/// Whether the panel opens when the window is gone ("Começar").
#[derive(Default)]
pub struct OnboardingState {
    show_panel_after_close: AtomicBool,
}

fn title(locale: Locale) -> String {
    Catalog::embedded().t(locale, "onboarding.title", &[])
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Step 1: from `setup`, after the tray and the panel exist.
pub fn open_if_first_launch(app: &AppHandle, settings: &Settings) {
    if settings.onboarded {
        return;
    }
    log::info!("onboarding: shown (first launch)");
    post(app, "onboarding", open);
}

/// Step 2. Main thread.
fn open(app: &AppHandle) {
    if window(app).is_some() {
        return;
    }
    dock::show(app);
    let view = app.state::<SettingsState>().view();
    let w = match build(app, view.locale, view.settings.text_size) {
        Ok(w) => w,
        Err(e) => {
            // The flag stays false: shown next launch.
            log::error!("onboarding: window could not be built: {e}");
            dock::release(app, LABEL, false);
            return;
        }
    };
    let handle = app.clone();
    w.on_window_event(move |event| {
        // SPEC-0015 §3.6: Breathbar is the active app while onboarding is focused.
        crate::notify::focus::on_window_event(LABEL, event);
        if let tauri::WindowEvent::Destroyed = event {
            destroyed(&handle);
        }
    });
    app_windows::arm_ready_fallback(app, LABEL);
}

fn build(app: &AppHandle, locale: Locale, size: TextSize) -> tauri::Result<WebviewWindow> {
    let work_area = work_area_height(app.primary_monitor().ok().flatten());
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title(title(locale))
        .inner_size(ONBOARDING_WIDTH, fit(height_for(size), work_area))
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .center()
        // Shown by `onboarding_ready`, after the first render: no white flash.
        .visible(false)
        .theme(None)
        .build()
}

/// Step 3, `onboarding_ready`: show and focus (activates the app; fine on a
/// first launch the user started).
pub fn ready(app: &AppHandle) {
    post(app, "onboarding ready", |app| {
        app_windows::show_if_hidden(app, LABEL);
    });
}

/// Step 4, `finish_onboarding`: "Começar" (`true`) or Cmd-W (`false`).
pub fn finish(app: &AppHandle, show_panel: bool) {
    app.state::<OnboardingState>()
        .show_panel_after_close
        .store(show_panel, Ordering::SeqCst);
    post(app, "onboarding close", |app| {
        if let Some(w) = window(app)
            && let Err(e) = w.close()
        {
            log::error!("onboarding: close failed: {e}");
        }
    });
}

/// Step 5: any way of closing (red button included). Main thread.
fn destroyed(app: &AppHandle) {
    let show_panel = app
        .state::<OnboardingState>()
        .show_panel_after_close
        .swap(false, Ordering::SeqCst);
    // The fsync'd save must not run on the main thread.
    let handle = app.clone();
    std::thread::spawn(move || {
        if apply::mark_onboarded(&handle).is_err() {
            log::error!("onboarding: could not save that it was seen");
        }
    });
    dock::release(app, LABEL, show_panel);
    if show_panel {
        panel::reopen(app);
    }
    log::info!("onboarding: done (panel={show_panel})");
}

/// SPEC-0013 §3.3 step 6 for this window: title in the new language, height
/// for the new text size.
pub fn on_settings_changed(app: &AppHandle, old: &Settings, new: &Settings, locale: Locale) {
    let language = old.language != new.language;
    let size = old.text_size != new.text_size;
    let new_size = new.text_size;
    if !(language || size) || window(app).is_none() {
        return;
    }
    post(app, "an onboarding settings change", move |app| {
        let Some(w) = window(app) else {
            return;
        };
        if language && let Err(e) = w.set_title(&title(locale)) {
            log::error!("onboarding: set_title failed: {e}");
        }
        if size {
            let work_area = work_area_height(w.current_monitor().ok().flatten());
            let target = LogicalSize::new(ONBOARDING_WIDTH, fit(height_for(new_size), work_area));
            if let Err(e) = w.set_size(target) {
                log::error!("onboarding: set_size failed: {e}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_grow_with_the_text_size_and_fit_the_screen() {
        let sizes = [TextSize::Normal, TextSize::Large, TextSize::Xlarge];
        assert!(
            sizes
                .windows(2)
                .all(|w| height_for(w[0]) < height_for(w[1]))
        );
        // A 1440×900 screen with the Dock: the window fits, the content scrolls.
        assert_eq!(fit(height_for(TextSize::Xlarge), Some(800.0)), 772.0);
        assert_eq!(fit(height_for(TextSize::Normal), Some(800.0)), 665.0);
    }

    /// Regression (owner's Mac check, 2026-12-20): at 610 pt "Get started"
    /// was clipped. Every size leaves the margin above the measured content.
    #[test]
    fn heights_leave_a_margin_above_the_measured_content() {
        for (size, measured) in MEASURED {
            assert!(
                height_for(size) >= measured + HEIGHT_MARGIN,
                "{size:?}: {} < {measured} + {HEIGHT_MARGIN}",
                height_for(size)
            );
        }
    }
}
