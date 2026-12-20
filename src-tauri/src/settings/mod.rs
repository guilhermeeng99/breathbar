//! The user's settings (SPEC-0013 §3.1): language, text size, menu bar
//! display mode, the mode C metric (SPEC-0017) and the storage opt-ins
//! (SPEC-0019 §3.7). PURE: types, defaults and `effective_locale`. The file lives
//! in `file.rs`, the managed state and the apply chain in `apply.rs`.

pub mod apply;
pub mod file;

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
/// without a version bump. Commands take a `SettingsPatch`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    /// The Downloads opt-in (SPEC-0019 §3.7, FR-40): the scanner may open
    /// `~/Downloads`. Turning it on runs one prompt-causing open at once.
    #[serde(default)]
    pub scan_downloads: bool,
    /// The `node_modules` opt-in (SPEC-0019 §3.7, FR-40), read by SPEC-0018's
    /// `ScanOptions.node_modules` at the start of each scan.
    #[serde(default)]
    pub scan_node_modules: bool,
}

/// The `set_settings` input: only the fields being changed. Strict: unknown
/// fields and unknown values are rejected; a missing field means "unchanged".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    pub language: Option<LanguagePref>,
    pub text_size: Option<TextSize>,
    pub display_mode: Option<DisplayMode>,
    pub tray_metric: Option<TrayMetric>,
    pub scan_downloads: Option<bool>,
    pub scan_node_modules: Option<bool>,
}

impl Settings {
    pub fn merged(self, patch: SettingsPatch) -> Settings {
        Settings {
            language: patch.language.unwrap_or(self.language),
            text_size: patch.text_size.unwrap_or(self.text_size),
            display_mode: patch.display_mode.unwrap_or(self.display_mode),
            tray_metric: patch.tray_metric.unwrap_or(self.tray_metric),
            scan_downloads: patch.scan_downloads.unwrap_or(self.scan_downloads),
            scan_node_modules: patch.scan_node_modules.unwrap_or(self.scan_node_modules),
        }
    }

    /// What the status item title is built from.
    pub fn tray_display(&self) -> TrayDisplay {
        TrayDisplay {
            mode: self.display_mode,
            metric: self.tray_metric,
        }
    }
}

/// What the WebViews get: the settings, the locale they resolve to, and the
/// number of accepted changes in this run (0 at launch).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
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
