//! SPEC-0019 AC-4 (`refresh`), AC-5 (`awaiting_grant`) and AC-11 (ACL, exit
//! rule), with the fakes of `hooks_fakes`. AC-10 is in `hooks_optin_tests`.

use std::path::{Path, PathBuf};

use super::hooks::*;
use super::hooks_fakes::*;
use super::{FakeFda, FdaState, Trigger};
use crate::state::{self, SharedAppState};
use crate::system_links::SettingsPane;

// --- AC-4 ---

#[test]
fn before_scan_probes_on_the_caller_thread_and_returns_the_value() {
    let d = super::AccessState::default();
    assert_eq!((d.fda, d.checked_at.is_none()), (FdaState::Unknown, true));
    let env = Fake::with(&[("Library/Safari", Err(libc::EPERM))]);
    assert_eq!(
        refresh_with(&env, &NoSpawn, Trigger::BeforeScan),
        FdaState::Denied
    );
    let me = std::thread::current().id();
    assert!(!env.threads().is_empty());
    assert!(env.threads().iter().all(|t| *t == me));
    let s = state::lock(env.shared());
    assert_eq!(s.access.fda, FdaState::Denied);
    assert!(s.access.checked_at.is_some());
}

#[test]
fn launch_and_panel_shown_use_the_spawner() {
    for why in [Trigger::Launch, Trigger::PanelShown] {
        let env = Fake::with(&[("Library/Safari", Ok(()))]);
        let spawner = JoinSpawn::default();
        // The stored value at the time of the call (the job then ran).
        let _ = refresh_with(&env, &spawner, why);
        assert_eq!(spawner.used(), 1, "{why:?}");
        let me = std::thread::current().id();
        assert!(env.threads().iter().all(|t| *t != me), "{why:?}");
        assert_eq!(state::lock(env.shared()).access.fda, FdaState::Granted);
        // Returns the stored value at once (a spawner that never runs the job).
        env.set(&[]);
        assert_eq!(refresh_with(&env, &KeepSpawn, why), FdaState::Granted);
    }
}

#[test]
fn a_change_publishes_once_and_requests_one_rescan() {
    let env = Fake::with(&[("Library/Safari", Err(libc::EPERM))]);
    // First probe: published, but no rescan (the first scan will see it).
    refresh_now(&env, Trigger::Launch);
    assert_eq!((env.publishes(), env.rescans()), (1, 0));
    // No change: nothing.
    env.reset_counts();
    refresh_now(&env, Trigger::PanelShown);
    assert_eq!((env.publishes(), env.rescans()), (0, 0));
    // A change: one publish, one rescan; `Granted` clears `awaiting_grant`.
    state::lock(env.shared()).access.awaiting_grant = true;
    env.set(&[(".Trash", Ok(()))]);
    refresh_now(&env, Trigger::PanelShown);
    assert_eq!((env.publishes(), env.rescans()), (1, 1));
    assert!(!state::lock(env.shared()).access.awaiting_grant);
    // `BeforeScan`: publish, never a rescan.
    env.reset_counts();
    env.set(&[("Library/Mail", Err(libc::EPERM))]);
    assert_eq!(refresh_now(&env, Trigger::BeforeScan), FdaState::Denied);
    assert_eq!((env.publishes(), env.rescans()), (1, 0));
}

#[test]
fn a_grant_before_a_relaunch_rescans_against_the_cached_report() {
    let env = Fake::with(&[("Library/Safari", Ok(()))]);
    state::lock(env.shared()).storage_scan.report = Some(report(false));
    refresh_now(&env, Trigger::Launch);
    assert_eq!(env.rescans(), 1, "cached report saw no FDA");
    env.reset_counts();
    state::lock(env.shared()).storage_scan.report = Some(report(true));
    refresh_now(&env, Trigger::PanelShown);
    assert_eq!(env.rescans(), 0, "report agrees");
}

#[test]
fn wants_rescan_table() {
    use Trigger::{BeforeScan, Launch, PanelShown};
    // (why, first, changed, last, granted_now, running) -> want
    let rows = [
        (BeforeScan, false, true, Some(false), true, false, false),
        (PanelShown, false, true, Some(false), true, true, false),
        (PanelShown, false, true, Some(false), true, false, true),
        (PanelShown, false, false, Some(true), false, false, true),
        (PanelShown, false, true, Some(true), true, false, false),
        (PanelShown, false, true, None, true, false, true),
        (Launch, true, true, None, false, false, false),
        (Launch, true, true, Some(false), true, false, true),
        (Launch, false, false, None, false, false, false),
    ];
    for (why, first, changed, last, now, running, want) in rows {
        assert_eq!(
            wants_rescan(why, first, changed, last, now, running),
            want,
            "{why:?} {first} {changed} {last:?} {now} {running}"
        );
    }
}

#[test]
fn a_fake_denial_does_not_rescan_forever() {
    // Real Granted, fake denied on the real home: the scan context (and so
    // the report) says "no FDA"; that agrees with the context now.
    let env = Fake::with(&[("Library/Safari", Ok(()))]);
    {
        let mut s = state::lock(env.shared());
        s.access.fake = Some(FakeFda {
            value: FdaState::Denied,
            fixture_home: false,
        });
        s.storage_scan.report = Some(report(false));
    }
    refresh_now(&env, Trigger::PanelShown);
    assert_eq!(env.rescans(), 0);
}

// --- AC-5 ---

#[test]
fn opening_the_fda_pane_sets_awaiting_grant() {
    let shared = SharedAppState::default();
    note_settings_opened_in(&shared, SettingsPane::Storage);
    note_settings_opened_in(&shared, SettingsPane::FilesAndFolders);
    assert!(!state::lock(&shared).access.awaiting_grant);
    note_settings_opened_in(&shared, SettingsPane::FullDiskAccess);
    assert!(state::lock(&shared).access.awaiting_grant);
    let granted = SharedAppState::default();
    state::lock(&granted).access.fda = FdaState::Granted;
    note_settings_opened_in(&granted, SettingsPane::FullDiskAccess);
    assert!(!state::lock(&granted).access.awaiting_grant);
}

// --- AC-11 ---

#[test]
fn new_commands_are_panel_only() {
    let build = include_str!("../../build.rs");
    let main = include_str!("../../capabilities/main.json");
    let settings = include_str!("../../capabilities/settings.json");
    for (command, permission) in [
        ("allow_downloads", "allow-allow-downloads"),
        ("relaunch_breathbar", "allow-relaunch-breathbar"),
    ] {
        assert!(build.contains(&format!("\"{command}\"")), "{command}");
        assert!(main.contains(&format!("\"{permission}\"")), "{permission}");
        assert!(!settings.contains(permission), "{permission}");
    }
    assert!(!main.contains("allow-set-settings"));
}

/// Every source line that names `ExitRequested` must sit in a handler that
/// also names `RESTART_EXIT_CODE` (SPEC-0022 §3 exit rule): otherwise
/// "Reabrir o Breathbar" could be cancelled by `prevent_exit`.
#[test]
fn exit_requested_handlers_exempt_restart() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() > 10);
    let this = file!().rsplit('/').next().unwrap();
    for file in files.iter().filter(|f| !f.ends_with(this)) {
        let text = std::fs::read_to_string(file).unwrap();
        if text.contains("ExitRequested") {
            assert!(
                text.contains("RESTART_EXIT_CODE") && text.contains("prevent_exit"),
                "{}: an ExitRequested handler must exempt RESTART_EXIT_CODE",
                file.display()
            );
        }
    }
}
