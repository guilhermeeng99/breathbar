//! SPEC-0019 AC-10 (the opt-in hooks of step 8a, `allow_downloads` through
//! the real apply chain) and the Downloads re-check after a denial.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::Trigger;
use super::hooks::*;
use super::hooks_fakes::*;
use crate::i18n::Locale;
use crate::settings::Settings;
use crate::settings::apply::{self, SettingsState};
use crate::state;

// --- AC-10 ---

fn prefs(scan_downloads: bool, scan_node_modules: bool) -> Settings {
    Settings {
        scan_downloads,
        scan_node_modules,
        ..Settings::default()
    }
}

#[test]
fn downloads_hook_runs_one_open_and_one_rescan_from_false_only() {
    let downloads = PathBuf::from(HOME).join("Downloads");
    for (result, denied) in [(Err(libc::EPERM), true), (Ok(()), false)] {
        let env = Fake::with(&[("Downloads", result)]);
        state::lock(env.shared()).access.downloads_denied = !denied;
        let spawner = JoinSpawn::default();
        on_settings_changed_with(&env, &spawner, &prefs(false, false), &prefs(true, false));
        assert_eq!(spawner.used(), 1);
        assert_eq!(env.opened(), vec![downloads.clone()]);
        assert_eq!(env.rescans(), 1);
        assert_eq!(state::lock(env.shared()).access.downloads_denied, denied);
    }
    for (old, new) in [(false, false), (true, true), (true, false)] {
        let env = Fake::default();
        let spawner = JoinSpawn::default();
        on_settings_changed_with(&env, &spawner, &prefs(old, false), &prefs(new, false));
        assert_eq!((spawner.used(), env.rescans()), (0, 0), "{old} -> {new}");
        assert!(env.opened().is_empty());
    }
}

#[test]
fn node_modules_hook_requests_one_rescan_and_opens_nothing() {
    let env = Fake::default();
    let spawner = JoinSpawn::default();
    on_settings_changed_with(&env, &spawner, &prefs(false, false), &prefs(false, true));
    assert_eq!((spawner.used(), env.rescans()), (0, 1));
    assert!(env.opened().is_empty());
    for (old, new) in [(false, false), (true, true), (true, false)] {
        let env = Fake::default();
        on_settings_changed_with(&env, &spawner, &prefs(false, old), &prefs(false, new));
        assert_eq!(env.rescans(), 0, "{old} -> {new}");
    }
}

/// AC-10 through the real chain: `allow_downloads_patch()` applied with
/// `apply::set_with` (what `apply::set`, and so the `allow_downloads`
/// command, runs) reaches step 8a once from `false`, and not at all when the
/// opt-in is already on (`Unchanged`).
#[test]
fn allow_downloads_runs_the_apply_chain_and_step_8a() {
    let state = SettingsState::new(Settings::default(), None, Locale::PtBr);
    let env = Fake::with(&[("Downloads", Ok(()))]);
    let spawner = JoinSpawn::default();
    let mut steps = 0;
    let hook = |old: &Settings, new: &Settings| on_settings_changed_with(&env, &spawner, old, new);
    let view = apply::set_with(&state, allow_downloads_patch(), |_, _| steps += 1, hook).unwrap();
    assert_eq!(view.settings, prefs(true, false), "only its field");
    assert_eq!(steps, 1);
    assert_eq!(spawner.used(), 1);
    assert_eq!(env.opened(), vec![PathBuf::from(HOME).join("Downloads")]);
    assert_eq!(env.rescans(), 1);

    env.reset_counts();
    let mut steps = 0;
    let hook = |old: &Settings, new: &Settings| on_settings_changed_with(&env, &spawner, old, new);
    apply::set_with(&state, allow_downloads_patch(), |_, _| steps += 1, hook).unwrap();
    assert_eq!((steps, spawner.used(), env.rescans()), (0, 1, 0));
    assert!(env.opened().is_empty());
}

/// The wiring the test above cannot reach without an `AppHandle`: the
/// command is `apply::set`, and `set` passes the real step 8a.
#[test]
fn allow_downloads_and_set_are_wired_to_the_hook() {
    let hooks = include_str!("hooks.rs");
    assert!(hooks.contains("apply::set(&app, allow_downloads_patch())"));
    let apply = include_str!("../settings/apply.rs");
    assert!(apply.contains("crate::privacy::hooks::on_settings_changed(app, old, new)"));
}

// --- Downloads re-check (SPEC-0019 code review fix) ---

fn denied_env(result: Result<(), i32>, scan_downloads: bool) -> Fake {
    let env = Fake::with(&[("Downloads", result), ("Library/Safari", Err(libc::EPERM))]);
    env.0.scan_downloads.store(scan_downloads, Ordering::SeqCst);
    state::lock(env.shared()).access.downloads_denied = true;
    env
}

/// Denied, then allowed in System Settings: the next panel show clears the
/// flag and asks for one rescan; no relaunch, no toggle.
#[test]
fn a_denial_allowed_later_is_lifted_on_panel_show() {
    let env = denied_env(Err(libc::EPERM), true);
    let spawner = JoinSpawn::default();
    refresh_with(&env, &spawner, Trigger::PanelShown);
    let downloads = PathBuf::from(HOME).join("Downloads");
    assert!(env.opened().contains(&downloads));
    assert!(
        state::lock(env.shared()).access.downloads_denied,
        "still denied"
    );
    let first = env.rescans();

    env.set(&[("Downloads", Ok(())), ("Library/Safari", Err(libc::EPERM))]);
    refresh_with(&env, &spawner, Trigger::PanelShown);
    assert!(!state::lock(env.shared()).access.downloads_denied);
    assert_eq!(env.rescans(), first + 1);

    // Nothing left to re-check: Downloads is not opened again.
    env.reset_counts();
    refresh_with(&env, &spawner, Trigger::PanelShown);
    assert!(!env.opened().contains(&downloads));
}

#[test]
fn recheck_touches_nothing_unless_opted_in_and_denied() {
    let downloads = PathBuf::from(HOME).join("Downloads");
    // Opt-in off: never opened, the flag stays.
    let env = denied_env(Ok(()), false);
    assert!(!recheck_downloads(&env));
    assert!(env.opened().is_empty());
    assert!(state::lock(env.shared()).access.downloads_denied);
    // Not denied: never opened.
    let env = denied_env(Ok(()), true);
    state::lock(env.shared()).access.downloads_denied = false;
    assert!(!recheck_downloads(&env));
    assert!(env.opened().is_empty());
    // Opted in and denied: one open; success clears the flag.
    let env = denied_env(Ok(()), true);
    assert!(recheck_downloads(&env));
    assert_eq!(env.opened(), vec![downloads]);
    assert!(!state::lock(env.shared()).access.downloads_denied);
    // `Launch` does not re-check (the launch scan's own open decides).
    let env = denied_env(Ok(()), true);
    refresh_with(&env, &JoinSpawn::default(), Trigger::Launch);
    assert!(state::lock(env.shared()).access.downloads_denied);
}
