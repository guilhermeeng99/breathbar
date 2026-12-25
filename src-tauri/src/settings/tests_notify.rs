//! SPEC-0015 AC-8: notifications in the settings file, the redacting
//! `Debug`, `set_app_muted` and the shared `update`.

use std::convert::Infallible;

use super::*;
use crate::settings::apply::{UpdateError, change_line, loaded_line};
use crate::settings::mute::{MuteError, mute_error, next, snapshot_name};

const SECRET_KEY: &str = "exe:/Users/x/bin/secret";

fn secret() -> MutedApp {
    MutedApp {
        key: SECRET_KEY.into(),
        name: "Secret".into(),
    }
}

fn mute(state: &SettingsState, key: &str, name: Option<&str>) -> Result<Update, MuteError> {
    state
        .apply(|s| next(s, key, true, name))
        .map_err(mute_error)
}

#[test]
fn defaults_are_on_and_empty_and_match_an_empty_file() {
    let d = Settings::default();
    assert!(d.notifications_enabled);
    assert!(d.muted_apps.is_empty());
    // A field missing from the hand-written `Default` would differ here.
    assert_eq!(from_json(r#"{"version":1}"#), Ok(d.clone()));
    let json = to_json(&d);
    assert!(
        json.contains(r#""trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"#),
        "{json}"
    );
    assert_eq!(json, DEFAULT_JSON);
}

#[test]
fn an_old_file_loads_with_notifications_on() {
    let old =
        from_json(r#"{"version":1,"language":"en","displayMode":"b","trayMetric":"cpu"}"#).unwrap();
    assert!(old.notifications_enabled);
    assert!(old.muted_apps.is_empty());
}

#[test]
fn debug_is_redacted() {
    let s = Settings {
        muted_apps: vec![secret()],
        ..Settings::default()
    };
    let text = format!("{s:?}");
    assert!(text.contains("muted_apps: 1"), "{text}");
    assert!(
        !text.contains("secret") && !text.contains("Secret"),
        "{text}"
    );
    assert_eq!(format!("{:?}", secret()), "MutedApp { .. }");
    // Step 9 of a language change, and setup's `loaded` line.
    let en = s.merged(patch(r#"{"language":"en"}"#).unwrap());
    for line in [change_line(&s, &en), loaded_line(&s)] {
        assert!(
            !line.contains("secret") && !line.contains("Secret"),
            "{line}"
        );
        assert!(line.contains("muted_apps: 1"), "{line}");
    }
}

#[test]
fn muted_entries_ignore_unknown_fields_and_reject_damage() {
    let extra = r#"{"version":1,"mutedApps":[{"key":"k","name":"n","mutedAt":1}]}"#;
    let s = from_json(extra).unwrap();
    assert_eq!(s.muted_apps[0].key, "k");
    let long_key = "k".repeat(MUTED_KEY_MAX + 1);
    let long_name = "n".repeat(MUTED_NAME_MAX + 1);
    let many: Vec<String> = (0..=MAX_MUTED)
        .map(|i| format!(r#"{{"key":"k{i}","name":"n"}}"#))
        .collect();
    for bad in [
        r#"{"version":1,"mutedApps":[{"key":"","name":"n"}]}"#.to_owned(),
        format!(r#"{{"version":1,"mutedApps":[{{"key":"{long_key}","name":"n"}}]}}"#),
        format!(r#"{{"version":1,"mutedApps":[{{"key":"k","name":"{long_name}"}}]}}"#),
        r#"{"version":1,"mutedApps":[{"key":"k","name":"a"},{"key":"k","name":"b"}]}"#.to_owned(),
        format!(r#"{{"version":1,"mutedApps":[{}]}}"#, many.join(",")),
        r#"{"version":1,"notificationsEnabled":"yes"}"#.to_owned(),
        r#"{"version":1,"mutedApps":[{"key":"k"}]}"#.to_owned(),
    ] {
        assert!(from_json(&bad).is_err(), "{bad}");
    }
    let ok_name = "é".repeat(MUTED_NAME_MAX);
    let ok = format!(r#"{{"version":1,"mutedApps":[{{"key":"k","name":"{ok_name}"}}]}}"#);
    assert!(from_json(&ok).is_ok());
}

#[test]
fn the_notifications_patch_saves_and_bumps_the_revision() {
    let dir = temp_dir("notify-patch");
    let path = dir.join(FILE_NAME);
    let state = SettingsState::new(Settings::default(), Some(path.clone()), Locale::En);
    let off = patch(r#"{"notificationsEnabled":false}"#).unwrap();
    assert!(matches!(state.update(off), Ok(Update::Changed { view, .. }) if view.revision == 1));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains(r#""notificationsEnabled":false"#)
    );
    assert!(!state.notify_prefs().enabled);
    assert!(patch(r#"{"mutedApps":[]}"#).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn set_app_muted_rules() {
    let dir = temp_dir("mute");
    let path = dir.join(FILE_NAME);
    let state = SettingsState::new(Settings::default(), Some(path.clone()), Locale::En);
    // Not in the snapshot.
    assert_eq!(mute(&state, "exe:/gone", None), Err(MuteError::Unknown));
    assert!(!path.exists());
    // In the snapshot: appended with the snapshot's name (cut to 64).
    let long = "N".repeat(70);
    let Ok(Update::Changed { view, .. }) = mute(&state, "exe:/usr/bin/yes", Some(&long)) else {
        panic!("expected a change");
    };
    assert_eq!(
        view.settings.muted_apps[0].name.chars().count(),
        MUTED_NAME_MAX
    );
    assert_eq!(state.notify_prefs().muted, ["exe:/usr/bin/yes"]);
    // Again: no save.
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        mute(&state, "exe:/usr/bin/yes", Some("yes")),
        Ok(Update::Unchanged(_))
    ));
    assert!(!path.exists());
    // Unmute absent: no save; unmute present: removed.
    let unmute = |key: &str| {
        state
            .apply(|s| next(s, key, false, None))
            .map_err(mute_error)
    };
    assert!(matches!(unmute("exe:/other"), Ok(Update::Unchanged(_))));
    assert!(matches!(
        unmute("exe:/usr/bin/yes"),
        Ok(Update::Changed { .. })
    ));
    assert!(state.notify_prefs().muted.is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_key_the_file_cannot_hold_is_never_muted() {
    let dir = temp_dir("mute-long-key");
    let path = dir.join(FILE_NAME);
    let state = SettingsState::new(Settings::default(), Some(path.clone()), Locale::En);
    // Over MUTED_KEY_MAX bytes (e.g. `own:exe:` + a very long path): rejected,
    // nothing saved, so the next launch cannot move settings.json aside.
    let long = format!("own:exe:/{}", "p".repeat(MUTED_KEY_MAX));
    assert!(long.len() > MUTED_KEY_MAX);
    assert_eq!(mute(&state, &long, Some("node")), Err(MuteError::Unknown));
    assert_eq!(mute(&state, "", Some("node")), Err(MuteError::Unknown));
    assert!(!path.exists());
    assert!(state.notify_prefs().muted.is_empty());
    // Exactly MUTED_KEY_MAX bytes: muted, and the saved file loads back.
    let max = "k".repeat(MUTED_KEY_MAX);
    let Ok(Update::Changed { view, .. }) = mute(&state, &max, Some("node")) else {
        panic!("expected a change");
    };
    assert_eq!(
        from_json(&to_json(&view.settings)),
        Ok(view.settings.clone())
    );
    assert_eq!(
        from_json(&fs::read_to_string(&path).unwrap()),
        Ok(view.settings)
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_101st_mute_is_full() {
    let full = Settings {
        muted_apps: (0..MAX_MUTED)
            .map(|i| MutedApp {
                key: format!("k{i}"),
                name: "n".into(),
            })
            .collect(),
        ..Settings::default()
    };
    let state = SettingsState::new(full, None, Locale::En);
    assert_eq!(mute(&state, "k-new", Some("n")), Err(MuteError::Full));
    // Already muted still answers with the view.
    assert!(matches!(
        mute(&state, "k0", Some("n")),
        Ok(Update::Unchanged(_))
    ));
}

#[cfg(unix)]
#[test]
fn a_failing_save_is_save_and_changes_nothing() {
    let dir = read_only_dir("mute-ro");
    let state = SettingsState::new(Settings::default(), Some(dir.join(FILE_NAME)), Locale::En);
    assert_eq!(mute(&state, "k", Some("n")), Err(MuteError::Save));
    assert_eq!(state.view().revision, 0);
    assert!(state.notify_prefs().muted.is_empty());
    cleanup_read_only(&dir);
    for (e, code) in [
        (MuteError::Unknown, "\"unknown\""),
        (MuteError::Full, "\"full\""),
        (MuteError::Save, "\"save\""),
    ] {
        assert_eq!(serde_json::to_string(&e).unwrap(), code);
    }
}

#[test]
fn a_rejected_update_changes_nothing() {
    let dir = temp_dir("rejected");
    let path = dir.join(FILE_NAME);
    let state = SettingsState::new(Settings::default(), Some(path.clone()), Locale::En);
    let r = state.apply(|_| Err::<Settings, _>("no"));
    assert_eq!(r, Err(UpdateError::Rejected("no")));
    assert_eq!(state.view().revision, 0);
    assert!(!path.exists());
    let same = state.apply(|s| Ok::<_, Infallible>(s.clone()));
    assert!(matches!(same, Ok(Update::Unchanged(v)) if v.revision == 0));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_name_comes_from_the_snapshot() {
    use crate::health::tests::{app, snapshot};
    let snap = snapshot(
        std::time::Instant::now(),
        vec![app("exe:/usr/bin/yes", "yes", 7, 1, 99.0)],
    );
    assert_eq!(
        snapshot_name(Some(&snap), "exe:/usr/bin/yes"),
        Some("yes".into())
    );
    assert_eq!(snapshot_name(Some(&snap), "exe:/x"), None);
    assert_eq!(snapshot_name(None, "exe:/usr/bin/yes"), None);
}
