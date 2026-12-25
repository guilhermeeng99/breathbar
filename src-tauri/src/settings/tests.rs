//! SPEC-0013 AC-1–AC-4; SPEC-0017 AC-7; SPEC-0019 AC-9; the removed
//! `onboarded` field. SPEC-0015 AC-8 is in `tests_notify.rs`.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

#[cfg(unix)]
use super::apply::SettingsError;
use super::apply::{SettingsState, Update};
use super::file::{self, BAD_FILE_NAME, FILE_NAME, SettingsFileError, from_json, to_json};
use super::*;

/// SPEC-0013 AC-1's full golden (SPEC-0022 §3.6/AC-7: merged after SPEC-0019).
const DEFAULT_JSON: &str = r#"{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"scanDownloads":false,"scanNodeModules":false,"autoCheckUpdates":true}"#;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bb-settings-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

// --- AC-1 ---

#[test]
fn defaults_and_exact_default_json() {
    let d = Settings::default();
    assert_eq!(d.language, LanguagePref::System);
    assert_eq!(d.text_size, TextSize::Normal);
    assert_eq!(d.display_mode, DisplayMode::A);
    assert_eq!(d.tray_metric, TrayMetric::Memory);
    assert_eq!(to_json(&d), DEFAULT_JSON);
}

#[test]
fn round_trip_and_lenient_fields() {
    let s = Settings {
        language: LanguagePref::En,
        text_size: TextSize::Xlarge,
        display_mode: DisplayMode::B,
        tray_metric: TrayMetric::Cpu,
        notifications_enabled: false,
        muted_apps: vec![MutedApp {
            key: "exe:/usr/bin/yes".into(),
            name: "yes".into(),
        }],
        scan_downloads: true,
        scan_node_modules: false,
        auto_check_updates: false,
    };
    assert_eq!(from_json(&to_json(&s)), Ok(s.clone()));
    assert_eq!(
        to_json(&s),
        r#"{"version":1,"language":"en","textSize":"xlarge","displayMode":"b","trayMetric":"cpu","notificationsEnabled":false,"mutedApps":[{"key":"exe:/usr/bin/yes","name":"yes"}],"scanDownloads":true,"scanNodeModules":false,"autoCheckUpdates":false}"#
    );
    assert_eq!(from_json(r#"{"version":1}"#), Ok(Settings::default()));
    let with_unknown = r#"{"version":1,"language":"pt-BR","theme":"dark"}"#;
    assert_eq!(
        from_json(with_unknown).map(|s| s.language),
        Ok(LanguagePref::PtBr)
    );
}

#[test]
fn bad_files_are_errors() {
    assert_eq!(
        from_json(r#"{"version":2}"#),
        Err(SettingsFileError::Version(Some(2)))
    );
    assert_eq!(from_json("{}"), Err(SettingsFileError::Version(None)));
    for bad in [
        r#"{"version":1,"displayMode":"e"}"#,
        r#"{"version":1,"trayMetric":"gpu"}"#,
        r#"{"version":1,"textSize":"huge"}"#,
        r#"{"version":1,"language":"fr"}"#,
        r#"{"version":1,"language":"#,
        "[]",
        "{",
    ] {
        assert!(from_json(bad).is_err(), "{bad}");
    }
}

// --- AC-2 ---

#[test]
fn effective_locale_all_cases() {
    use crate::i18n::Locale::{En, PtBr};
    for system in [PtBr, En] {
        assert_eq!(effective_locale(LanguagePref::System, system), system);
        assert_eq!(effective_locale(LanguagePref::PtBr, system), PtBr);
        assert_eq!(effective_locale(LanguagePref::En, system), En);
    }
}

// --- AC-3 ---

#[test]
fn missing_file_is_defaults_and_creates_nothing() {
    let dir = temp_dir("missing");
    let path = dir.join(FILE_NAME);
    assert_eq!(file::load(&path).unwrap(), Settings::default());
    let (s, kept) = file::open(Some(path.clone()));
    assert!(s.notifications_enabled);
    assert_eq!((s, kept), (Settings::default(), Some(path)));
    assert!(names(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn save_then_load_leaves_no_tmp() {
    let dir = temp_dir("save");
    let path = dir.join("sub").join(FILE_NAME);
    let s = Settings {
        text_size: TextSize::Large,
        ..Settings::default()
    };
    file::save(&path, &s).unwrap();
    assert_eq!(file::load(&path).unwrap(), s);
    assert_eq!(names(&dir.join("sub")), vec![FILE_NAME.to_owned()]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn corrupt_file_is_moved_aside() {
    let dir = temp_dir("corrupt");
    let path = dir.join(FILE_NAME);
    fs::write(&path, "{").unwrap();
    fs::write(dir.join(BAD_FILE_NAME), "older").unwrap();
    let (s, kept) = file::open(Some(path.clone()));
    assert_eq!(s, Settings::default());
    assert!(s.notifications_enabled);
    assert_eq!(kept, Some(path));
    assert_eq!(names(&dir), vec![BAD_FILE_NAME.to_owned()]);
    assert_eq!(fs::read_to_string(dir.join(BAD_FILE_NAME)).unwrap(), "{");
    fs::remove_dir_all(&dir).unwrap();
}

/// A directory nobody may write to.
#[cfg(unix)]
fn read_only_dir(name: &str) -> PathBuf {
    let dir = temp_dir(name);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    dir
}

#[cfg(unix)]
fn cleanup_read_only(dir: &std::path::Path) {
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn save_into_a_read_only_directory_fails() {
    let dir = read_only_dir("ro");
    assert!(file::save(&dir.join(FILE_NAME), &Settings::default()).is_err());
    cleanup_read_only(&dir);
}

// --- AC-4 ---

fn patch(json: &str) -> Result<SettingsPatch, serde_json::Error> {
    serde_json::from_str(json)
}

#[test]
fn set_saves_only_real_changes() {
    let dir = temp_dir("set");
    let path = dir.join(FILE_NAME);
    let state = SettingsState::new(Settings::default(), Some(path.clone()), Locale::PtBr);
    assert_eq!(state.view().revision, 0);
    assert_eq!(state.view().locale, Locale::PtBr);

    // Empty patch and same value: no save, no revision change.
    for p in [
        patch("{}").unwrap(),
        patch(r#"{"displayMode":"a"}"#).unwrap(),
    ] {
        assert!(matches!(state.update(p), Ok(Update::Unchanged(v)) if v.revision == 0));
    }
    assert!(!path.exists());

    // Two patches in different fields: both end up in the file.
    let b = patch(r#"{"displayMode":"b"}"#).unwrap();
    let Ok(Update::Changed { old, view }) = state.update(b) else {
        panic!("expected a change");
    };
    assert_eq!(old, Settings::default());
    assert_eq!(view.revision, 1);
    let large = patch(r#"{"textSize":"large"}"#).unwrap();
    assert!(matches!(state.update(large), Ok(Update::Changed { view, .. }) if view.revision == 2));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        r#"{"version":1,"language":"system","textSize":"large","displayMode":"b","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"scanDownloads":false,"scanNodeModules":false,"autoCheckUpdates":true}"#
    );

    // Language → locale.
    let en = patch(r#"{"language":"en"}"#).unwrap();
    assert!(
        matches!(state.update(en), Ok(Update::Changed { view, .. }) if view.locale == Locale::En)
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_failed_save_changes_nothing() {
    let dir = read_only_dir("setfail");
    let path = dir.join(FILE_NAME);
    let state = SettingsState::new(Settings::default(), Some(path.clone()), Locale::En);
    let b = patch(r#"{"displayMode":"b"}"#).unwrap();
    assert_eq!(state.update(b), Err(SettingsError::Save));
    let view = state.view();
    assert_eq!((view.settings, view.revision), (Settings::default(), 0));
    assert!(!path.exists());
    cleanup_read_only(&dir);
    assert_eq!(
        serde_json::to_string(&SettingsError::Save).unwrap(),
        "\"save\""
    );
}

#[test]
fn without_a_path_changes_apply_in_memory() {
    let state = SettingsState::new(Settings::default(), None, Locale::En);
    let b = patch(r#"{"displayMode":"b"}"#).unwrap();
    assert!(matches!(state.update(b), Ok(Update::Changed { .. })));
    assert_eq!(state.view().settings.display_mode, DisplayMode::B);
}

#[test]
fn patch_is_strict() {
    assert_eq!(patch("{}").unwrap(), SettingsPatch::default());
    for bad in [
        r#"{"displayMode":"e"}"#,
        r#"{"trayMetric":"gpu"}"#,
        r#"{"textSize":"huge"}"#,
        r#"{"theme":"dark"}"#,
        r#"{"language":"fr"}"#,
    ] {
        assert!(patch(bad).is_err(), "{bad}");
    }
}

#[test]
fn view_serialises_for_the_frontend() {
    let view = SettingsView {
        settings: Settings::default(),
        locale: Locale::PtBr,
        revision: 3,
    };
    assert_eq!(
        serde_json::to_string(&view).unwrap(),
        r#"{"settings":{"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"scanDownloads":false,"scanNodeModules":false,"autoCheckUpdates":true},"locale":"pt-BR","revision":3}"#
    );
}

// --- SPEC-0017 AC-7 ---

#[test]
fn modes_c_and_d_and_the_metric_parse_in_file_and_patch() {
    for (json, mode) in [("c", DisplayMode::C), ("d", DisplayMode::D)] {
        let file = format!(r#"{{"version":1,"displayMode":"{json}"}}"#);
        assert_eq!(from_json(&file).map(|s| s.display_mode), Ok(mode));
        let p = patch(&format!(r#"{{"displayMode":"{json}"}}"#)).unwrap();
        assert_eq!(p.display_mode, Some(mode));
    }
    let file = from_json(r#"{"version":1,"trayMetric":"cpu"}"#).unwrap();
    assert_eq!(file.tray_metric, TrayMetric::Cpu);
    assert_eq!(
        patch(r#"{"trayMetric":"cpu"}"#).unwrap().tray_metric,
        Some(TrayMetric::Cpu)
    );
    // An M3 file (no trayMetric) loads as memory.
    let old = from_json(r#"{"version":1,"language":"en","displayMode":"b"}"#).unwrap();
    assert_eq!(old.tray_metric, TrayMetric::Memory);
    let json = to_json(&Settings::default());
    assert!(
        json.contains(r#""displayMode":"a","trayMetric":"memory""#),
        "{json}"
    );
}

#[test]
fn a_metric_patch_keeps_the_mode() {
    let state = SettingsState::new(
        Settings {
            display_mode: DisplayMode::C,
            ..Settings::default()
        },
        None,
        Locale::En,
    );
    let disk = patch(r#"{"trayMetric":"disk"}"#).unwrap();
    let Ok(Update::Changed { view, .. }) = state.update(disk) else {
        panic!("expected a change");
    };
    assert_eq!(view.settings.display_mode, DisplayMode::C);
    assert_eq!(view.settings.tray_metric, TrayMetric::Disk);
    assert_eq!(
        view.settings.tray_display(),
        crate::tray::TrayDisplay {
            mode: shown_mode(DisplayMode::C, cfg!(target_os = "macos")),
            metric: TrayMetric::Disk
        }
    );
    // Switching away and back keeps the metric.
    let a = patch(r#"{"displayMode":"a"}"#).unwrap();
    let c = patch(r#"{"displayMode":"c"}"#).unwrap();
    assert!(state.update(a).is_ok() && state.update(c).is_ok());
    assert_eq!(state.view().settings.tray_metric, TrayMetric::Disk);
}

// --- SPEC-0033 AC-6 ---

#[test]
fn the_mode_is_a_where_no_text_is_possible() {
    use DisplayMode::{A, B, C, D};
    for stored in [A, B, C, D] {
        assert_eq!(shown_mode(stored, true), stored);
        assert_eq!(shown_mode(stored, false), A);
        // The file and the pages keep what was chosen.
        let settings = Settings {
            display_mode: stored,
            ..Settings::default()
        };
        let shown = settings.tray_display().mode;
        assert_eq!(shown, shown_mode(stored, cfg!(target_os = "macos")));
        assert_eq!(settings.display_mode, stored);
        let json = serde_json::to_value(&settings).unwrap();
        assert_eq!(json["displayMode"], serde_json::to_value(stored).unwrap());
    }
}

// --- SPEC-0019 AC-9 ---

#[test]
fn storage_opt_ins_default_off_and_follow_muted_apps() {
    let d = Settings::default();
    assert!(!d.scan_downloads && !d.scan_node_modules);
    assert_eq!(from_json(r#"{"version":1}"#), Ok(d.clone()));
    // Canonical order (SPEC-0019 §3.7): scanDownloads right after
    // SPEC-0015's `mutedApps`, then scanNodeModules (SPEC-0022's field follows).
    let json = to_json(&d);
    assert!(
        json.contains(r#""mutedApps":[],"scanDownloads":false,"scanNodeModules":false,"#),
        "{json}"
    );
    let file = from_json(r#"{"version":1,"scanDownloads":true,"scanNodeModules":true}"#).unwrap();
    assert!(file.scan_downloads && file.scan_node_modules);
}

#[test]
fn storage_opt_in_patches_change_only_their_field() {
    let p = patch(r#"{"scanDownloads":true}"#).unwrap();
    assert_eq!(
        p,
        SettingsPatch {
            scan_downloads: Some(true),
            ..SettingsPatch::default()
        }
    );
    let merged = Settings::default().merged(p);
    assert_eq!(
        merged,
        Settings {
            scan_downloads: true,
            ..Settings::default()
        }
    );
    let n = patch(r#"{"scanNodeModules":true}"#).unwrap();
    assert!(Settings::default().merged(n).scan_node_modules);
    for bad in [r#"{"scanDownloads":"yes"}"#, r#"{"scanNodeModules":1}"#] {
        assert!(patch(bad).is_err(), "{bad}");
    }
}

#[path = "tests_notify.rs"]
mod notify;

// --- The removed `onboarded` field (owner, 2026-12-21) ---

/// A v1 file written while the onboarding existed still loads: `onboarded`
/// is ignored, every other field kept, and the next save drops it.
#[test]
fn old_file_with_onboarded_loads_and_is_rewritten_without_it() {
    let old = r#"{"version":1,"language":"en","textSize":"large","displayMode":"b","trayMetric":"cpu","notificationsEnabled":false,"mutedApps":[{"key":"exe:/usr/bin/yes","name":"yes"}],"onboarded":true,"scanDownloads":true,"scanNodeModules":true,"autoCheckUpdates":false}"#;
    let expected = Settings {
        language: LanguagePref::En,
        text_size: TextSize::Large,
        display_mode: DisplayMode::B,
        tray_metric: TrayMetric::Cpu,
        notifications_enabled: false,
        muted_apps: vec![MutedApp {
            key: "exe:/usr/bin/yes".into(),
            name: "yes".into(),
        }],
        scan_downloads: true,
        scan_node_modules: true,
        auto_check_updates: false,
    };
    assert_eq!(from_json(old), Ok(expected.clone()));

    // Through the real file and apply chain: the next accepted change saves
    // the file without `onboarded`, still version 1.
    let dir = temp_dir("old-onboarded");
    let path = dir.join(FILE_NAME);
    fs::write(&path, old).unwrap();
    let (loaded, saved_path) = file::open(Some(path.clone()));
    assert_eq!(loaded, expected);
    assert_eq!(names(&dir), vec![FILE_NAME.to_string()], "not moved aside");
    let state = SettingsState::new(loaded, saved_path, Locale::En);
    let Ok(Update::Changed { view, .. }) = state.update(patch(r#"{"textSize":"normal"}"#).unwrap())
    else {
        panic!("expected a change");
    };
    let written = fs::read_to_string(&path).unwrap();
    assert!(!written.contains("onboarded"), "{written}");
    assert!(written.starts_with(r#"{"version":1,"#), "{written}");
    assert_eq!(
        from_json(&written),
        Ok(Settings {
            text_size: TextSize::Normal,
            ..expected
        })
    );
    assert_eq!(view.settings.text_size, TextSize::Normal);
    // Not a field any more: a patch naming it is still rejected.
    assert!(patch(r#"{"onboarded":true}"#).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_rejected_change_saves_nothing() {
    use super::apply::UpdateError;
    let dir = temp_dir("rejected");
    let path = dir.join(FILE_NAME);
    let state = SettingsState::new(Settings::default(), Some(path.clone()), Locale::En);
    assert_eq!(
        state.apply(|_| Err::<Settings, _>("no")),
        Err(UpdateError::Rejected("no"))
    );
    assert_eq!(state.view().revision, 0);
    assert!(!path.exists());
    fs::remove_dir_all(&dir).unwrap();
}
