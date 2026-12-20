//! SPEC-0019 AC-4 (`refresh`), AC-5 (`awaiting_grant`), AC-10 (opt-in
//! hooks) and AC-11 (ACL, exit rule), with a fake `Env` and spawners.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use super::fda::Opener;
use super::hooks::*;
use super::{FakeFda, FdaState, Trigger};
use crate::settings::Settings;
use crate::state::{self, SharedAppState};
use crate::storage_scan::ScanReport;
use crate::system_links::SettingsPane;

const HOME: &str = "/Users/u";

#[derive(Default)]
struct Inner {
    shared: SharedAppState,
    results: Mutex<HashMap<&'static str, Result<(), i32>>>,
    opened: Mutex<Vec<(PathBuf, ThreadId)>>,
    publishes: AtomicUsize,
    rescans: AtomicUsize,
}

impl Opener for Inner {
    fn open_dir(&self, home: &Path, rel: &str) -> Result<(), i32> {
        let mut opened = self.opened.lock().unwrap();
        opened.push((home.join(rel), std::thread::current().id()));
        *self
            .results
            .lock()
            .unwrap()
            .get(rel)
            .unwrap_or(&Err(libc::ENOENT))
    }
}

#[derive(Clone, Default)]
struct Fake(Arc<Inner>);

impl Fake {
    fn with(results: &[(&'static str, Result<(), i32>)]) -> Self {
        let f = Fake::default();
        f.set(results);
        f
    }
    fn set(&self, results: &[(&'static str, Result<(), i32>)]) {
        *self.0.results.lock().unwrap() = results.iter().copied().collect();
    }
    fn opened(&self) -> Vec<PathBuf> {
        self.0
            .opened
            .lock()
            .unwrap()
            .iter()
            .map(|(p, _)| p.clone())
            .collect()
    }
    fn threads(&self) -> Vec<ThreadId> {
        self.0
            .opened
            .lock()
            .unwrap()
            .iter()
            .map(|(_, t)| *t)
            .collect()
    }
    fn publishes(&self) -> usize {
        self.0.publishes.load(Ordering::SeqCst)
    }
    fn rescans(&self) -> usize {
        self.0.rescans.load(Ordering::SeqCst)
    }
    fn reset_counts(&self) {
        self.0.opened.lock().unwrap().clear();
        self.0.publishes.store(0, Ordering::SeqCst);
        self.0.rescans.store(0, Ordering::SeqCst);
    }
}

impl Env for Fake {
    fn shared(&self) -> &SharedAppState {
        &self.0.shared
    }
    fn home(&self) -> Option<PathBuf> {
        Some(PathBuf::from(HOME))
    }
    fn downloads_home(&self) -> Option<PathBuf> {
        Some(PathBuf::from(HOME))
    }
    fn opener(&self) -> &dyn Opener {
        &*self.0
    }
    fn publish(&self) {
        self.0.publishes.fetch_add(1, Ordering::SeqCst);
    }
    fn request_rescan(&self) {
        self.0.rescans.fetch_add(1, Ordering::SeqCst);
    }
}

/// Runs each job on a new thread and waits for it; counts the jobs.
#[derive(Default)]
struct JoinSpawn(AtomicUsize);

impl Spawn for JoinSpawn {
    fn spawn(&self, job: Box<dyn FnOnce() + Send + 'static>) {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(job).join().unwrap();
    }
}

impl JoinSpawn {
    fn used(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// Keeps the job without running it.
struct KeepSpawn;

impl Spawn for KeepSpawn {
    fn spawn(&self, _: Box<dyn FnOnce() + Send + 'static>) {}
}

struct NoSpawn;

impl Spawn for NoSpawn {
    fn spawn(&self, _: Box<dyn FnOnce() + Send + 'static>) {
        panic!("BeforeScan must not spawn");
    }
}

fn report(full_disk_access: bool) -> Arc<ScanReport> {
    Arc::new(ScanReport {
        scanned_at_unix: 1,
        duration_ms: 1,
        cpu_ms: 1,
        full_disk_access,
        categories: vec![],
        local_snapshots: None,
    })
}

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
        on_settings_changed_with(&env, &spawner, prefs(false, false), prefs(true, false));
        assert_eq!(spawner.used(), 1);
        assert_eq!(env.opened(), vec![downloads.clone()]);
        assert_eq!(env.rescans(), 1);
        assert_eq!(state::lock(env.shared()).access.downloads_denied, denied);
    }
    // allow_downloads applies exactly `scanDownloads: true` (same chain).
    let p = allow_downloads_patch();
    assert_eq!(p.scan_downloads, Some(true));
    assert_eq!(
        Settings::default().merged(p),
        prefs(true, false),
        "only its field"
    );
    for (old, new) in [(false, false), (true, true), (true, false)] {
        let env = Fake::default();
        let spawner = JoinSpawn::default();
        on_settings_changed_with(&env, &spawner, prefs(old, false), prefs(new, false));
        assert_eq!((spawner.used(), env.rescans()), (0, 0), "{old} -> {new}");
        assert!(env.opened().is_empty());
    }
}

#[test]
fn node_modules_hook_requests_one_rescan_and_opens_nothing() {
    let env = Fake::default();
    let spawner = JoinSpawn::default();
    on_settings_changed_with(&env, &spawner, prefs(false, false), prefs(false, true));
    assert_eq!((spawner.used(), env.rescans()), (0, 1));
    assert!(env.opened().is_empty());
    for (old, new) in [(false, false), (true, true), (true, false)] {
        let env = Fake::default();
        on_settings_changed_with(&env, &spawner, prefs(false, old), prefs(false, new));
        assert_eq!(env.rescans(), 0, "{old} -> {new}");
    }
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
