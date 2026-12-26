//! SPEC-0034 AC-8 on Windows and Linux: no Full Disk Access, and Downloads only
//! with its switch.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::fda::{Opener, RealOpener};
use super::hooks::{Env, Spawn, on_settings_changed_with, refresh_with};
use super::{BlockReason, FdaState, Trigger};
use crate::settings::Settings;
use crate::state::{self, SharedAppState};
use crate::storage_scan::reader_tests::{Fixture, category, options};
use crate::storage_scan::{CategoryId, CategoryStatus};

#[derive(Clone, Default)]
struct Fake {
    shared: Arc<SharedAppState>,
    rescans: Arc<AtomicUsize>,
}

impl Env for Fake {
    fn shared(&self) -> &SharedAppState {
        &self.shared
    }
    fn home(&self) -> Option<PathBuf> {
        Some("/nonexistent-bb".into())
    }
    fn downloads_home(&self) -> Option<PathBuf> {
        self.home()
    }
    fn opener(&self) -> &dyn Opener {
        &RealOpener
    }
    fn scan_downloads(&self) -> bool {
        true
    }
    fn publish(&self) {}
    fn request_rescan(&self) {
        self.rescans.fetch_add(1, Ordering::SeqCst);
    }
}

/// Runs the job at once.
struct Here;

impl Spawn for Here {
    fn spawn(&self, job: Box<dyn FnOnce() + Send + 'static>) {
        job();
    }
}

#[test]
fn probe_is_granted() {
    let env = Fake::default();
    for why in [Trigger::Launch, Trigger::PanelShown, Trigger::BeforeScan] {
        refresh_with(&env, &Here, why);
        let state = state::lock(env.shared());
        assert_eq!(state.access.fda, FdaState::Granted, "{why:?}");
        assert!(!state.access.awaiting_grant && !state.access.downloads_denied);
    }
    // No probe changes anything, so none of them asks for a scan.
    assert_eq!(env.rescans.load(Ordering::SeqCst), 0);
    assert_eq!(RealOpener.open_dir(Path::new("/x"), "Downloads"), Ok(()));
}

#[test]
fn downloads_needs_the_switch() {
    let env = Fake::default();
    let on = Settings {
        scan_downloads: true,
        ..Settings::default()
    };
    on_settings_changed_with(&env, &Here, &Settings::default(), &on);
    assert_eq!(env.rescans.load(Ordering::SeqCst), 1);
    assert!(!state::lock(env.shared()).access.downloads_denied);
    on_settings_changed_with(&env, &Here, &on, &Settings::default());
    assert_eq!(env.rescans.load(Ordering::SeqCst), 1, "only when turned on");

    let home = Fixture::new("downloads");
    home.file("Downloads/film", 100_000);
    home.file("Downloads/app/node_modules/x", 100_000);
    let downloads = home.at("Downloads");
    let out = home.scan(&options(true), false);
    assert!(!out.attempted.iter().any(|p| p.starts_with(&downloads)));
    let row = category(&out, CategoryId::Downloads).unwrap();
    assert_eq!((row.status, row.bytes), (CategoryStatus::Blocked, 0));
    let places: Vec<_> = out.blocked.iter().map(|b| (&b.root, b.reason)).collect();
    assert_eq!(places, [(&downloads, BlockReason::DownloadsNotAllowed)]);
    assert!(!out.downloads_denied);

    let out = home.scan(&options(true), true);
    let row = category(&out, CategoryId::Downloads).unwrap();
    assert_eq!(row.status, CategoryStatus::Measured);
    assert!(row.bytes >= 200_000, "{}", row.bytes);
    assert_eq!(out.blocked, []);
    // Counted there, so not a second time in the search.
    let modules = category(&out, CategoryId::NodeModules).unwrap();
    assert_eq!((modules.bytes, modules.node_modules_dirs), (0, 0));
}
