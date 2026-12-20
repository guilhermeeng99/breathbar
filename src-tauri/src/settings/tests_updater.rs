//! SPEC-0022 AC-7: the `autoCheckUpdates` setting (§3.6).

use super::apply::{SettingsState, Update};
use super::file::{from_json, to_json};
use super::*;

#[test]
fn defaults_on_for_a_missing_or_old_file() {
    assert!(Settings::default().auto_check_updates);
    // A missing file opens as the defaults.
    let (missing, _) = file::open(None);
    assert!(missing.auto_check_updates);
    // A file written before SPEC-0022 (every earlier field, no autoCheckUpdates).
    let old = r#"{"version":1,"language":"en","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":true,"scanDownloads":false,"scanNodeModules":false}"#;
    let s = from_json(old).unwrap();
    assert!(s.auto_check_updates);
    assert_eq!(s.language, LanguagePref::En);
}

#[test]
fn is_the_last_field() {
    let json = to_json(&Settings::default());
    assert!(
        json.ends_with(r#","scanNodeModules":false,"autoCheckUpdates":true}"#),
        "{json}"
    );
    let off = Settings {
        auto_check_updates: false,
        ..Settings::default()
    };
    assert_eq!(from_json(&to_json(&off)), Ok(off));
}

#[test]
fn patch_changes_only_its_field_and_is_strict() {
    let p: SettingsPatch = serde_json::from_str(r#"{"autoCheckUpdates":false}"#).unwrap();
    assert_eq!(p.auto_check_updates, Some(false));
    let merged = Settings::default().merged(p);
    assert_eq!(
        merged,
        Settings {
            auto_check_updates: false,
            ..Settings::default()
        }
    );
    for bad in [r#"{"autoCheckUpdates":"no"}"#, r#"{"autoCheckUpdates":0}"#] {
        assert!(serde_json::from_str::<SettingsPatch>(bad).is_err(), "{bad}");
    }
    let state = SettingsState::new(Settings::default(), None, crate::i18n::Locale::En);
    let Ok(Update::Changed { old, view }) = state.update(p) else {
        panic!("expected a change");
    };
    assert!(old.auto_check_updates && !view.settings.auto_check_updates);
}
