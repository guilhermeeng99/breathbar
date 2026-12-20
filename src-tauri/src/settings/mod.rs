//! The user's settings (SPEC-0013 §3.1): language, text size, menu bar
//! display mode, the mode C metric (SPEC-0017), notifications and muted apps
//! (SPEC-0015), whether the first-launch onboarding was seen (SPEC-0016),
//! the storage opt-ins (SPEC-0019 §3.7) and automatic update checks
//! (SPEC-0022 §3.6). PURE: types,
//! defaults and `effective_locale`. The file lives in `file.rs`, the managed
//! state and the apply chain in `apply.rs`.

pub mod apply;
pub mod file;
pub mod mute;

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::i18n::Locale;
use crate::tray::metric::TrayDisplay;
pub use crate::tray::metric::TrayMetric;
pub use crate::tray::view::DisplayMode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguagePref {
    /// The system language, resolved once at launch (SPEC-0006).
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

/// FR-62: root `rem` × 1.0 / 1.15 / 1.3: `"normal"` | `"large"` | `"xlarge"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextSize {
    #[default]
    Normal,
    Large,
    Xlarge,
}

/// `#[serde(default)]` serves the file parser only: later specs add fields
/// without a version bump. Commands take a `SettingsPatch`. Declaration order
/// is the JSON order (SPEC-0015 §3.7 canonical order). Not `Copy` (the muted
/// list); `Default` and `Debug` are hand-written (below).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub language: LanguagePref,
    #[serde(default)]
    pub text_size: TextSize,
    #[serde(default)]
    pub display_mode: DisplayMode,
    /// The number of mode C (SPEC-0017), kept in every mode.
    #[serde(default)]
    pub tray_metric: TrayMetric,
    /// FR-51: notifications on (default) or off (SPEC-0015).
    #[serde(default = "default_notifications_enabled")]
    pub notifications_enabled: bool,
    /// Apps the user asked not to be notified about (SPEC-0015 §3.7).
    #[serde(default)]
    pub muted_apps: Vec<MutedApp>,
    /// The onboarding was closed once (SPEC-0016 §3.7). Declared after
    /// `muted_apps` and before SPEC-0019's opt-ins (canonical order); set only
    /// by `apply::mark_onboarded`, never by a `SettingsPatch`.
    #[serde(default)]
    pub onboarded: bool,
    /// The Downloads opt-in (SPEC-0019 §3.7, FR-40): the scanner may open
    /// `~/Downloads`. Turning it on runs one prompt-causing open at once.
    #[serde(default)]
    pub scan_downloads: bool,
    /// The `node_modules` opt-in (SPEC-0019 §3.7, FR-40), read by SPEC-0018's
    /// `ScanOptions.node_modules` at the start of each scan.
    #[serde(default)]
    pub scan_node_modules: bool,
    /// FR-65: check for and download updates automatically (SPEC-0022 §3.6).
    /// Last in the canonical order; on by default, the switch is the opt-out.
    #[serde(default = "default_auto_check_updates")]
    pub auto_check_updates: bool,
}

/// Shared by the serde field default and `Settings::default()`, so a missing
/// file, a moved-aside file and an old file all give `true`.
fn default_notifications_enabled() -> bool {
    true
}

/// Same rule for `autoCheckUpdates` (SPEC-0022 §3.6).
fn default_auto_check_updates() -> bool {
    true
}

impl Default for Settings {
    /// Lists every field (struct-literal syntax: a new field is a compile error).
    fn default() -> Self {
        Settings {
            language: LanguagePref::default(),
            text_size: TextSize::default(),
            display_mode: DisplayMode::default(),
            tray_metric: TrayMetric::default(),
            notifications_enabled: default_notifications_enabled(),
            muted_apps: vec![],
            onboarded: false,
            scan_downloads: false,
            scan_node_modules: false,
            auto_check_updates: default_auto_check_updates(),
        }
    }
}

/// Redacting: muted-app keys contain paths and names are app names, and
/// SPEC-0013 logs whole `Settings` values at `info`. The list is a count.
impl fmt::Debug for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("language", &self.language)
            .field("text_size", &self.text_size)
            .field("display_mode", &self.display_mode)
            .field("tray_metric", &self.tray_metric)
            .field("notifications_enabled", &self.notifications_enabled)
            .field("muted_apps", &self.muted_apps.len())
            .field("onboarded", &self.onboarded)
            .field("scan_downloads", &self.scan_downloads)
            .field("scan_node_modules", &self.scan_node_modules)
            .field("auto_check_updates", &self.auto_check_updates)
            .finish()
    }
}

/// One muted app: `key` is an `AppUsage.key`, `name` its display name at the
/// time it was muted. Unknown fields inside an entry are ignored (downgrade-safe).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutedApp {
    pub key: String,
    pub name: String,
}

impl fmt::Debug for MutedApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MutedApp { .. }")
    }
}

/// At most this many muted apps (SPEC-0015 §3.7).
pub const MAX_MUTED: usize = 100;
/// A muted key longer than this many bytes makes the file invalid.
pub const MUTED_KEY_MAX: usize = 1024;
/// Muted names are cut to (and must not exceed) this many characters.
pub const MUTED_NAME_MAX: usize = 64;

/// The `set_settings` input: only the fields being changed. Strict: unknown
/// fields and unknown values are rejected; a missing field means "unchanged".
/// `mutedApps` is not here: it changes through `set_app_muted` only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    pub language: Option<LanguagePref>,
    pub text_size: Option<TextSize>,
    pub display_mode: Option<DisplayMode>,
    pub tray_metric: Option<TrayMetric>,
    pub notifications_enabled: Option<bool>,
    pub scan_downloads: Option<bool>,
    pub scan_node_modules: Option<bool>,
    pub auto_check_updates: Option<bool>,
}

impl Settings {
    pub fn merged(&self, patch: SettingsPatch) -> Settings {
        Settings {
            language: patch.language.unwrap_or(self.language),
            text_size: patch.text_size.unwrap_or(self.text_size),
            display_mode: patch.display_mode.unwrap_or(self.display_mode),
            tray_metric: patch.tray_metric.unwrap_or(self.tray_metric),
            notifications_enabled: patch
                .notifications_enabled
                .unwrap_or(self.notifications_enabled),
            muted_apps: self.muted_apps.clone(),
            onboarded: self.onboarded,
            scan_downloads: patch.scan_downloads.unwrap_or(self.scan_downloads),
            scan_node_modules: patch.scan_node_modules.unwrap_or(self.scan_node_modules),
            auto_check_updates: patch.auto_check_updates.unwrap_or(self.auto_check_updates),
        }
    }

    /// What the status item title is built from.
    pub fn tray_display(&self) -> TrayDisplay {
        TrayDisplay {
            mode: self.display_mode,
            metric: self.tray_metric,
        }
    }

    /// Whether `key` is muted.
    pub fn is_muted(&self, key: &str) -> bool {
        self.muted_apps.iter().any(|m| m.key == key)
    }
}

/// What the WebViews get: the settings, the locale they resolve to, and the
/// number of accepted changes in this run (0 at launch).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub settings: Settings,
    pub locale: Locale,
    pub revision: u64,
}

/// The language setting over the system locale (§3.1).
pub fn effective_locale(pref: LanguagePref, system: Locale) -> Locale {
    match pref {
        LanguagePref::System => system,
        LanguagePref::PtBr => Locale::PtBr,
        LanguagePref::En => Locale::En,
    }
}

/// Every catalog key Rust uses from `settings.*` (SPEC-0006's key test).
#[cfg(test)]
pub const KEYS: &[&str] = &["settings.window.title"];

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_updater;
