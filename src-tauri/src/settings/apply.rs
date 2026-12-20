//! Managed settings state and the apply chain (SPEC-0013 §3.3). Rust is the
//! single owner: WebViews read with `get_settings`, change with
//! `set_settings`, and hear `settings:changed`.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::{Settings, SettingsPatch, SettingsView, effective_locale, file};
use crate::i18n::{I18n, Locale};
use crate::{settings_window, tray};

pub const CHANGED_EVENT: &str = "settings:changed";

/// Why `set_settings` failed. Serialises as a string code (`"save"`), so the
/// frontend tells it apart from a rejected payload (Tauri's own message).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsError {
    Save,
}

#[derive(Debug)]
struct Current {
    settings: Settings,
    revision: u64,
}

/// What `update` did.
#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    /// Same value or empty patch: nothing saved, nothing to emit.
    Unchanged(SettingsView),
    Changed {
        old: Settings,
        view: SettingsView,
    },
}

pub struct SettingsState {
    inner: Mutex<Current>,
    /// `None`: changes apply for this run only (documented degradation).
    path: Option<PathBuf>,
    /// The system locale, resolved once at launch.
    system: Locale,
}

impl SettingsState {
    pub fn new(settings: Settings, path: Option<PathBuf>, system: Locale) -> Self {
        SettingsState {
            inner: Mutex::new(Current {
                settings,
                revision: 0,
            }),
            path,
            system,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Current> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn view_of(&self, c: &Current) -> SettingsView {
        SettingsView {
            settings: c.settings,
            locale: effective_locale(c.settings.language, self.system),
            revision: c.revision,
        }
    }

    pub fn view(&self) -> SettingsView {
        self.view_of(&self.lock())
    }

    /// Steps 1–3 of §3.3, under the lock, so concurrent calls are serialised
    /// and each merges into the latest value. A failed save changes nothing.
    pub fn update(&self, patch: SettingsPatch) -> Result<Update, SettingsError> {
        let mut current = self.lock();
        let old = current.settings;
        let next = old.merged(patch);
        if next == old {
            return Ok(Update::Unchanged(self.view_of(&current)));
        }
        if let Some(path) = &self.path
            && let Err(e) = file::save(path, &next)
        {
            log::error!("settings: save failed ({e})");
            return Err(SettingsError::Save);
        }
        current.settings = next;
        current.revision += 1;
        Ok(Update::Changed {
            old,
            view: self.view_of(&current),
        })
    }
}

pub fn get(app: &AppHandle) -> SettingsView {
    app.state::<SettingsState>().view()
}

/// §3.3. Steps 4–8a never fail the command: the file already holds the new
/// value, so each failure is logged and the next step still runs.
pub fn set(app: &AppHandle, patch: SettingsPatch) -> Result<SettingsView, SettingsError> {
    set_with(
        &app.state::<SettingsState>(),
        patch,
        |old, view| app_steps(app, old, view),
        // Step 8a (SPEC-0019 §3.7): the Downloads and `node_modules` opt-ins.
        |old, new| crate::privacy::hooks::on_settings_changed(app, old, new),
    )
}

/// Steps 1–3 (`update`); when the value changed, `steps` (4–8) and then
/// `hook` (8a) with `(old, new)`, then step 9. Split from [`set`] so tests
/// can run the real chain with a fake step 8a (SPEC-0019 code review fix).
pub fn set_with(
    state: &SettingsState,
    patch: SettingsPatch,
    steps: impl FnOnce(Settings, &SettingsView),
    hook: impl FnOnce(Settings, Settings),
) -> Result<SettingsView, SettingsError> {
    let (old, view) = match state.update(patch)? {
        Update::Unchanged(view) => return Ok(view),
        Update::Changed { old, view } => (old, view),
    };
    let new = view.settings;
    steps(old, &view);
    hook(old, new);
    log::info!("settings: {old:?} → {new:?}");
    Ok(view)
}

/// Steps 4–8.
fn app_steps(app: &AppHandle, old: Settings, view: &SettingsView) {
    let new = view.settings;
    app.state::<I18n>().set_current(view.locale);
    tray::set_prefs(app, new.tray_display(), view.locale);
    settings_window::on_settings_changed(app, old, new, view.locale);
    if let Err(e) = app.emit(CHANGED_EVENT, view) {
        log::error!("settings: could not emit {CHANGED_EVENT}: {e}");
    }
}
