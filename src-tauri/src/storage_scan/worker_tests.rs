//! AC-9 (worker), AC-10 (cache at thread start), AC-11 (failed attempt), the
//! `hot` rule of AC-8.

use std::path::Path;
use std::sync::mpsc;

use super::*;
use crate::privacy::BlockReason;
use crate::storage_scan::{CategoryId, RescanOutcome, decide};

const NOW: u64 = 1_797_760_800;

#[derive(Default)]
struct Fake {
    scans: Vec<Trigger>,
    saves: u32,
    /// Called inside each scan, with the shared state (to make requests).
    during: Option<Box<dyn FnMut(usize)>>,
    panic: bool,
}

impl Env for Fake {
    fn since_launch(&self) -> Duration {
        Duration::from_secs(3600)
    }
    fn now_unix(&self) -> u64 {
        NOW + self.scans.len() as u64
    }
    fn launch_delay(&self) -> Duration {
        cadence::LAUNCH_DELAY
    }
    fn scan(&mut self, trigger: Trigger) -> Result<Finished, String> {
        self.scans.push(trigger);
        if let Some(f) = self.during.as_mut() {
            f(self.scans.len());
        }
        if self.panic {
            panic!("injected");
        }
        Ok(Finished {
            report: report(NOW),
            blocked: vec![BlockedPlace {
                category: CategoryId::Trash,
                part: None,
                root: "/Users/u/.Trash".into(),
                reason: BlockReason::FullDiskAccess,
            }],
            downloads_denied: false,
            mounts_skipped: 0,
            probed: None,
        })
    }
    fn save(&mut self, _report: &ScanReport) {
        self.saves += 1;
    }
}

fn report(at: u64) -> ScanReport {
    ScanReport {
        scanned_at_unix: at,
        duration_ms: 1,
        cpu_ms: 1,
        full_disk_access: false,
        categories: Vec::new(),
        local_snapshots: None,
    }
}

fn shared() -> &'static SharedAppState {
    Box::leak(Box::default())
}

#[test]
fn two_requests_and_a_daily_wake_run_one_scan() {
    let s = shared();
    let (tx, rx) = mpsc::channel();
    for _ in 0..2 {
        let out = decide(
            &mut state::lock(s).storage_scan,
            RescanWhy::User,
            Instant::now(),
        );
        if out == RescanOutcome::Started {
            tx.send(ScanMsg::Rescan(RescanWhy::User)).unwrap();
        }
    }
    drop(tx);
    // `last` is None, so the planner also wants a daily scan right away.
    let mut env = Fake::default();
    run_loop(s, &rx, &mut env);
    assert_eq!(env.scans.len(), 1, "{:?}", env.scans);
    assert_eq!(env.saves, 1);
    let st = state::lock(s);
    assert!(!st.storage_scan.running && !st.storage_scan.last_failed);
    assert_eq!(st.storage_scan.last_attempt_unix, Some(NOW + 1));
    assert!(st.storage_scan.report.is_some());
    assert_eq!(st.access.blocked.as_ref().map(Vec::len), Some(1));
}

#[test]
fn rerun_runs_exactly_one_more() {
    let s = shared();
    let (tx, rx) = mpsc::channel::<ScanMsg>();
    let mut env = Fake {
        during: Some(Box::new(move |n| {
            if n == 1 {
                // An access change arrives while the first scan runs.
                let out = decide(
                    &mut state::lock(s).storage_scan,
                    RescanWhy::AccessChanged,
                    Instant::now(),
                );
                assert_eq!(out, RescanOutcome::AlreadyRunning);
            }
        })),
        ..Fake::default()
    };
    drop(tx);
    run_loop(s, &rx, &mut env);
    assert_eq!(env.scans, [Trigger::Daily, Trigger::OnDemand]);
    assert!(!state::lock(s).storage_scan.rerun);
}

#[test]
fn queued_access_change_runs_one_more() {
    let s = shared();
    let (tx, rx) = mpsc::channel();
    tx.send(ScanMsg::Rescan(RescanWhy::AccessChanged)).unwrap();
    tx.send(ScanMsg::Rescan(RescanWhy::User)).unwrap();
    let mut env = Fake::default();
    assert!(
        run_once(s, &rx, &mut env, Trigger::OnDemand),
        "an AccessChanged was drained"
    );
    assert!(rx.try_recv().is_err(), "drained");
}

#[test]
fn failed_attempt_keeps_the_previous_report() {
    let s = shared();
    state::lock(s).storage_scan.report = Some(Arc::new(report(100)));
    let (_tx, rx) = mpsc::channel();
    let mut env = Fake {
        panic: true,
        ..Fake::default()
    };
    run_once(s, &rx, &mut env, Trigger::Daily);
    let st = state::lock(s);
    assert!(st.storage_scan.last_failed);
    assert!(!st.storage_scan.running);
    assert_eq!(
        st.storage_scan.report.as_ref().unwrap().scanned_at_unix,
        100
    );
    assert_eq!(st.storage_scan.last_attempt_unix, Some(NOW + 1));
    assert_eq!(env.saves, 0);
}

#[test]
fn cached_report_reaches_state_with_rebuilt_paths() {
    let dir = std::env::temp_dir().join(format!("breathbar-scan-worker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(cache::FILE_NAME);
    cache::save(&path, &super::super::cache::tests::sample()).unwrap();
    let s = shared();
    load_cache_into(s, &path, Path::new("/Users/u"));
    let st = state::lock(s);
    let r = st.storage_scan.report.as_ref().unwrap();
    assert_eq!(st.storage_scan.last_attempt_unix, Some(r.scanned_at_unix));
    let caches = r
        .categories
        .iter()
        .find(|c| c.id == CategoryId::AppCaches)
        .unwrap();
    assert_eq!(caches.paths[0].path, Path::new("/Users/u/Library/Caches"));
    let nm = r
        .categories
        .iter()
        .find(|c| c.id == CategoryId::NodeModules)
        .unwrap();
    assert!(nm.paths.is_empty());
    assert!(st.access.blocked.is_none(), "None until the first scan");
    drop(st);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hot_is_serious_or_critical() {
    assert!(!is_hot(ThermalState::Nominal));
    assert!(!is_hot(ThermalState::Fair));
    assert!(is_hot(ThermalState::Serious));
    assert!(is_hot(ThermalState::Critical));
}
