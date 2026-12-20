//! Managed settings state and the apply chain (SPEC-0013 §3.3). Rust is the
//! single owner: WebViews read with `get_settings`, change with
//! `set_settings`, and hear `settings:changed`.

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::{Settings, SettingsPatch, SettingsView, effective_locale, file};
use crate::i18n::{I18n, Locale};
use crate::notify::NotifyPrefs;
use crate::{onboarding, settings_window, tray, updater};

pub const CHANGED_EVENT: &str = "settings:changed";

/// Why `set_settings` failed. Serialises as a string code (`"save"`), so the
/// frontend tells it apart from a rejected payload (Tauri's own message).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsError {
    Save,
}

/// Why a shared `update` failed (SPEC-0015 §3.7 / SPEC-0016 §3.7): the
/// closure refused the change, or the save failed. Either way nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateError<E> {
    Rejected(E),
    Save,
}

#[derive(Debug)]
struct Current {
    settings: Settings,
    revision: u64,
}

/// What a state update did.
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
            settings: c.settings.clone(),
            locale: effective_locale(c.settings.language, self.system),
            revision: c.revision,
        }
    }

    pub fn view(&self) -> SettingsView {
        self.view_of(&self.lock())
    }

    /// What the notification policy reads each tick (SPEC-0015 §3.7). Brief lock.
    pub fn notify_prefs(&self) -> NotifyPrefs {
        let c = self.lock();
        NotifyPrefs {
            enabled: c.settings.notifications_enabled,
            muted: c
                .settings
                .muted_apps
                .iter()
                .map(|m| m.key.clone())
                .collect(),
        }
    }

    /// Steps 1–3 of SPEC-0013 §3.3, under the lock, so concurrent calls are
    /// serialised and each `f` sees the latest value. A rejection or a failed
    /// save changes nothing.
    pub fn apply<E>(
        &self,
        f: impl FnOnce(&Settings) -> Result<Settings, E>,
    ) -> Result<Update, UpdateError<E>> {
        let mut current = self.lock();
        let next = f(&current.settings).map_err(UpdateError::Rejected)?;
        if next == current.settings {
            return Ok(Update::Unchanged(self.view_of(&current)));
        }
        if let Some(path) = &self.path
            && let Err(e) = file::save(path, &next)
        {
            log::error!("settings: save failed ({e})");
            return Err(UpdateError::Save);
        }
        let old = std::mem::replace(&mut current.settings, next);
        current.revision += 1;
        Ok(Update::Changed {
            old,
            view: self.view_of(&current),
        })
    }

    /// `apply` with a patch (tests).
    #[cfg(test)]
    pub fn update(&self, patch: SettingsPatch) -> Result<Update, SettingsError> {
        self.apply::<Infallible>(|s| Ok(s.merged(patch)))
            .map_err(save_error)
    }
}

/// `Infallible` rejections cannot happen; `Save` is the only error.
fn save_error(e: UpdateError<Infallible>) -> SettingsError {
    match e {
        UpdateError::Save => SettingsError::Save,
        UpdateError::Rejected(never) => match never {},
    }
}

pub fn get(app: &AppHandle) -> SettingsView {
    app.state::<SettingsState>().view()
}

pub fn notify_prefs(app: &AppHandle) -> NotifyPrefs {
    app.state::<SettingsState>().notify_prefs()
}

/// The shared apply chain (SPEC-0015 §3.7, SPEC-0016 §3.7): `f` computes the
/// next value under the lock; then SPEC-0013 §3.3 steps 4–9 (with SPEC-0019's
/// step 8a). Steps 4–8a never fail: the file already holds the new value, so
/// each failure is logged and the next step still runs.
pub fn update<E>(
    app: &AppHandle,
    f: impl FnOnce(&Settings) -> Result<Settings, E>,
) -> Result<SettingsView, UpdateError<E>> {
    update_with(
        &app.state::<SettingsState>(),
        f,
        |old, view| app_steps(app, old, view),
        // Step 8a (SPEC-0019 §3.7): the Downloads and `node_modules` opt-ins.
        |old, new| crate::privacy::hooks::on_settings_changed(app, old, new),
    )
}

/// Steps 1–3 (`SettingsState::apply`); when the value changed, `steps` (4–8)
/// and then `hook` (8a) with `(old, new)`, then step 9. Split from [`update`]
/// so tests can run the real chain with a fake step 8a (SPEC-0019 code review
/// fix).
pub fn update_with<E>(
    state: &SettingsState,
    f: impl FnOnce(&Settings) -> Result<Settings, E>,
    steps: impl FnOnce(&Settings, &SettingsView),
    hook: impl FnOnce(&Settings, &Settings),
) -> Result<SettingsView, UpdateError<E>> {
    let (old, view) = match state.apply(f)? {
        Update::Unchanged(view) => return Ok(view),
        Update::Changed { old, view } => (old, view),
    };
    steps(&old, &view);
    hook(&old, &view.settings);
    log::info!("{}", change_line(&old, &view.settings));
    Ok(view)
}

/// Steps 4–8.
fn app_steps(app: &AppHandle, old: &Settings, view: &SettingsView) {
    let new = &view.settings;
    app.state::<I18n>().set_current(view.locale);
    tray::set_prefs(app, new.tray_display(), view.locale);
    settings_window::on_settings_changed(app, old, new, view.locale);
    onboarding::on_settings_changed(app, old, new, view.locale);
    // SPEC-0022 §3.4: turning automatic checks on runs the panel rule.
    if old.auto_check_updates != new.auto_check_updates {
        updater::notify(app, updater::machine::Msg::PrefsChanged);
    }
    if let Err(e) = app.emit(CHANGED_EVENT, view) {
        log::error!("settings: could not emit {CHANGED_EVENT}: {e}");
    }
}

/// Step 9's line. `Settings`'s `Debug` is redacting: the muted list is a
/// count, never keys or names (SPEC-0015 §3.7).
pub fn change_line(old: &Settings, new: &Settings) -> String {
    format!("settings: {old:?} → {new:?}")
}

/// Setup's line (SPEC-0013 §3.12), through the same redacting `Debug`.
pub fn loaded_line(settings: &Settings) -> String {
    format!("settings: loaded {settings:?}")
}

/// `set_settings` (SPEC-0013 §3.3).
pub fn set(app: &AppHandle, patch: SettingsPatch) -> Result<SettingsView, SettingsError> {
    update::<Infallible>(app, |s| Ok(s.merged(patch))).map_err(save_error)
}

/// [`set`] over [`update_with`] (SPEC-0019 AC-10 tests).
#[cfg(test)]
pub fn set_with(
    state: &SettingsState,
    patch: SettingsPatch,
    steps: impl FnOnce(&Settings, &SettingsView),
    hook: impl FnOnce(&Settings, &Settings),
) -> Result<SettingsView, SettingsError> {
    update_with::<Infallible>(state, |s| Ok(s.merged(patch)), steps, hook).map_err(save_error)
}

/// The onboarding was closed (SPEC-0016 §3.8 step 5). Same value: nothing.
pub fn mark_onboarded(app: &AppHandle) -> Result<SettingsView, SettingsError> {
    update::<Infallible>(app, onboarded).map_err(save_error)
}

/// `mark_onboarded`'s change.
pub fn onboarded(s: &Settings) -> Result<Settings, Infallible> {
    Ok(Settings {
        onboarded: true,
        ..s.clone()
    })
}
