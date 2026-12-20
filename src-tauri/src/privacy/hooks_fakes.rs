//! The fake `Env` and spawners shared by the `privacy::hooks` tests.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use super::fda::Opener;
use super::hooks::{Env, Spawn};
use crate::state::SharedAppState;
use crate::storage_scan::ScanReport;

pub const HOME: &str = "/Users/u";

#[derive(Default)]
pub struct Inner {
    pub shared: SharedAppState,
    pub results: Mutex<HashMap<&'static str, Result<(), i32>>>,
    pub opened: Mutex<Vec<(PathBuf, ThreadId)>>,
    pub publishes: AtomicUsize,
    pub rescans: AtomicUsize,
    /// What `Env::scan_downloads` answers (off by default).
    pub scan_downloads: AtomicBool,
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
pub struct Fake(pub Arc<Inner>);

impl Fake {
    pub fn with(results: &[(&'static str, Result<(), i32>)]) -> Self {
        let f = Fake::default();
        f.set(results);
        f
    }
    pub fn set(&self, results: &[(&'static str, Result<(), i32>)]) {
        *self.0.results.lock().unwrap() = results.iter().copied().collect();
    }
    pub fn opened(&self) -> Vec<PathBuf> {
        self.0
            .opened
            .lock()
            .unwrap()
            .iter()
            .map(|(p, _)| p.clone())
            .collect()
    }
    pub fn threads(&self) -> Vec<ThreadId> {
        self.0
            .opened
            .lock()
            .unwrap()
            .iter()
            .map(|(_, t)| *t)
            .collect()
    }
    pub fn publishes(&self) -> usize {
        self.0.publishes.load(Ordering::SeqCst)
    }
    pub fn rescans(&self) -> usize {
        self.0.rescans.load(Ordering::SeqCst)
    }
    pub fn reset_counts(&self) {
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
    fn scan_downloads(&self) -> bool {
        self.0.scan_downloads.load(Ordering::SeqCst)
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
pub struct JoinSpawn(AtomicUsize);

impl Spawn for JoinSpawn {
    fn spawn(&self, job: Box<dyn FnOnce() + Send + 'static>) {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(job).join().unwrap();
    }
}

impl JoinSpawn {
    pub fn used(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// Keeps the job without running it.
pub struct KeepSpawn;

impl Spawn for KeepSpawn {
    fn spawn(&self, _: Box<dyn FnOnce() + Send + 'static>) {}
}

pub struct NoSpawn;

impl Spawn for NoSpawn {
    fn spawn(&self, _: Box<dyn FnOnce() + Send + 'static>) {
        panic!("BeforeScan must not spawn");
    }
}

pub fn report(full_disk_access: bool) -> Arc<ScanReport> {
    Arc::new(ScanReport {
        scanned_at_unix: 1,
        duration_ms: 1,
        cpu_ms: 1,
        full_disk_access,
        categories: vec![],
        local_snapshots: None,
    })
}
