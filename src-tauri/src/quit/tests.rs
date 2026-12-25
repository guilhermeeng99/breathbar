//! SPEC-0014 AC-1 (deny), AC-2 (plan, canon, escalation), AC-3 (filter).
//! The fake OS is shared with `tests_command.rs`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
#[cfg(target_os = "macos")]
use std::path::{Path, PathBuf};

use super::deny::DenyContext;
#[cfg(target_os = "macos")]
use super::deny::{DenyReason, check, is_system_path};
#[cfg(target_os = "macos")]
use super::os::{BsdInfo, filter};
use super::os::{
    GuiJob, GuiOutcome, KillResult, MainThreadTimeout, ProcOs, ProcState, QuitOs, Signal, escalate,
    run_gated,
};
use super::plan::{self, Target};
#[cfg(target_os = "macos")]
use super::plan::{canon, gui_match};

pub const SELF_KEY: &str = "io.github.guilhermeeng99.breathbar";
pub const SELF_PID: i32 = 4242;

pub fn ctx() -> DenyContext {
    DenyContext {
        self_key: SELF_KEY.into(),
        self_pid: SELF_PID,
    }
}

pub fn t(pid: i32, via_host: bool, ppid: Option<i32>) -> Target {
    Target {
        pid,
        start_secs: 1_000 + pid as u64,
        via_host,
        ppid,
    }
}

/// A process table, a GUI set and a log of every OS action.
#[derive(Default)]
pub struct FakeOs {
    /// pid → (start time, state); absent = gone.
    pub procs: RefCell<HashMap<i32, (u64, ProcState)>>,
    pub gui: HashSet<i32>,
    /// Pids that survive `SIGTERM` (`trap "" TERM`).
    pub traps_term: HashSet<i32>,
    /// `terminate()` ends a GUI pid at once.
    pub gui_exits: bool,
    /// No GUI pid accepts the request.
    pub refuses: bool,
    pub timeout: bool,
    pub kills: RefCell<Vec<(i32, Signal)>>,
    pub jobs: RefCell<Vec<GuiJob>>,
}

impl FakeOs {
    pub fn with(targets: &[Target]) -> Self {
        let os = Self::default();
        for x in targets {
            os.procs
                .borrow_mut()
                .insert(x.pid, (x.start_secs, ProcState::Alive));
        }
        os
    }

    pub fn exit(&self, pid: i32) {
        self.procs.borrow_mut().remove(&pid);
    }

    /// Kills and AppKit calls (the "OS calls" of AC-4/AC-5).
    pub fn actions(&self) -> usize {
        self.kills.borrow().len() + self.jobs.borrow().len()
    }
}

impl ProcOs for FakeOs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        match self.procs.borrow().get(&pid) {
            Some(&(start, state)) if start == start_secs => state,
            _ => ProcState::Gone,
        }
    }

    fn kill(&self, pid: i32, signal: Signal) -> KillResult {
        self.kills.borrow_mut().push((pid, signal));
        let state = self.procs.borrow().get(&pid).map(|p| p.1);
        match state {
            None | Some(ProcState::Gone) => KillResult::Gone,
            Some(ProcState::NotOwned) => KillResult::NotOwned,
            Some(ProcState::Alive) => {
                if signal == Signal::Kill || !self.traps_term.contains(&pid) {
                    self.exit(pid);
                }
                KillResult::Delivered
            }
        }
    }
}

impl QuitOs for FakeOs {
    fn gui(&self, job: GuiJob) -> Result<GuiOutcome, MainThreadTimeout> {
        self.jobs.borrow_mut().push(job.clone());
        if self.timeout {
            return Err(MainThreadTimeout);
        }
        let gui: Vec<i32> = job
            .pids
            .iter()
            .copied()
            .filter(|p| self.gui.contains(p))
            .collect();
        if self.gui_exits && !job.force {
            gui.iter().for_each(|&p| self.exit(p));
        }
        Ok(GuiOutcome {
            acted: if self.refuses { 0 } else { gui.len() },
            gui,
        })
    }
}

#[cfg(target_os = "macos")]
fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

/// AC-1.
#[cfg(target_os = "macos")]
#[test]
fn deny_list() {
    let c = ctx();
    let denied = |key: &str, bundle: Option<&str>| check(key, bundle.map(Path::new), &[500], &c);
    for id in [
        "com.apple.finder",
        "com.apple.dock",
        "com.apple.systemuiserver",
        "com.apple.loginwindow",
    ] {
        assert_eq!(denied(id, None), Some(DenyReason::Listed), "{id}");
    }
    for key in [
        "exe:/opt/x/WindowServer",
        "own:exe:/opt/x/loginwindow",
        "name:Finder",
        "own:name:SystemUIServer",
        "exe:/Users/u/bin/Dock",
        "bundle:/Users/u/Dock.app",
    ] {
        assert_eq!(denied(key, None), Some(DenyReason::Listed), "{key}");
    }
    assert_eq!(denied(SELF_KEY, None), Some(DenyReason::SelfApp));
    assert_eq!(
        check("own:exe:/x/breathbar", None, &[7, SELF_PID], &c),
        Some(DenyReason::SelfApp)
    );
    assert_eq!(check("com.x", None, &[1], &c), Some(DenyReason::Listed));
    for (key, bundle) in [
        (
            "com.apple.controlcenter",
            Some("/System/Library/CoreServices/ControlCenter.app"),
        ),
        ("exe:/usr/libexec/cloudd", None),
        ("exe:/usr/sbin/cfprefsd", None),
        (
            "exe:/System/Library/PrivateFrameworks/X.framework/photoanalysisd",
            None,
        ),
        (
            "exe:/System/Cryptexes/App/usr/libexec/SafariLaunchAgent",
            None,
        ),
    ] {
        assert_eq!(denied(key, bundle), Some(DenyReason::SystemPath), "{key}");
    }
    let wc = "own:exe:/Library/Apple/X/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent";
    assert_eq!(denied(wc, None), Some(DenyReason::SharedService));
    for (key, bundle) in [
        ("com.apple.notes", Some("/System/Applications/Notes.app")),
        (
            "com.apple.screensharing",
            Some("/System/Library/CoreServices/Applications/Screen Sharing.app"),
        ),
        ("com.google.chrome", Some("/Applications/Google Chrome.app")),
        ("own:exe:/usr/bin/yes", None),
        ("own:exe:/opt/homebrew/bin/node", None),
        (
            "com.apple.safari",
            Some("/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app"),
        ),
        (
            "com.apple.safari",
            Some("/System/Cryptexes/App/System/Applications/Safari.app"),
        ),
    ] {
        assert_eq!(denied(key, bundle), None, "{key}");
    }
    assert!(!is_system_path(&p("/Applications/Finder2.app")));
}

/// AC-2: the three rows of the §3.4 table, graceful.
#[test]
fn graceful_plan() {
    let gui: HashSet<i32> = [10].into();
    // GUI app: helpers untouched, via_extra pids get SIGTERM.
    let targets = [
        t(10, false, Some(1)),
        t(11, false, Some(10)),
        t(12, true, Some(99)),
    ];
    let shown: HashSet<i32> = [12].into();
    let plan = plan::graceful(&targets, &gui, &shown, true);
    assert_eq!(plan.sigterm, vec![12]);
    assert!(plan.sigkill.is_empty());
    assert_eq!(plan.watched, vec![10, 12]);
    // (a) gui and via_host: only terminate(); (b) a via_host renderer of the
    // gui pid and its child (two hops) get nothing.
    let electron = [
        t(10, true, Some(9)),
        t(11, true, Some(10)),
        t(13, true, Some(11)),
        t(14, true, Some(9)),
    ];
    let shown: HashSet<i32> = [14].into();
    let plan = plan::graceful(&electron, &gui, &shown, true);
    assert_eq!(plan.sigterm, vec![14]);
    assert_eq!(plan.mismatch, 0);
    // A via_extra pid the confirmation did not show is not signalled.
    let plan = plan::graceful(&electron, &gui, &HashSet::new(), true);
    assert!(plan.sigterm.is_empty());
    assert_eq!(plan.mismatch, 1);
    // App row with no GUI instance, and an own row: SIGTERM each target.
    let own = [
        t(20, false, Some(5)),
        t(21, false, Some(5)),
        t(22, false, Some(5)),
    ];
    let plan = plan::graceful(&own, &HashSet::new(), &HashSet::new(), false);
    assert_eq!(plan.sigterm, vec![20, 21, 22]);
    assert_eq!(plan.watched, vec![20, 21, 22]);
}

/// Code review fix: a GUI set was predicted (the confirmation showed only
/// `shown`) but AppKit found none: no pid outside `shown` is signalled.
#[test]
fn graceful_plan_predicted_gui_missing() {
    let targets = [
        t(10, false, Some(1)),
        t(11, false, Some(10)),
        t(13, true, Some(99)),
    ];
    let shown: HashSet<i32> = [13].into();
    let plan = plan::graceful(&targets, &HashSet::new(), &shown, true);
    assert_eq!(plan.sigterm, vec![13]);
    assert_eq!(plan.watched, vec![13]);
    assert_eq!(plan.mismatch, 2);
    let plan = plan::graceful(&targets, &HashSet::new(), &HashSet::new(), true);
    assert!(plan.sigterm.is_empty());
    assert!(plan.watched.is_empty());
}

/// AC-2: force sends SIGKILL to non-GUI targets and escalates GUI ones.
#[test]
fn force_plan() {
    let gui: HashSet<i32> = [10].into();
    let targets = [t(10, false, Some(1)), t(12, true, Some(99))];
    let plan = plan::force(&targets, &gui);
    assert_eq!(plan.sigkill, vec![12]);
    assert_eq!(plan.escalate, vec![targets[0]]);
    let plan = plan::force(&targets, &HashSet::new());
    assert_eq!(plan.sigkill, vec![10, 12]);
    assert!(plan.escalate.is_empty());
}

/// AC-2: the escalation re-checks each pid right before `SIGKILL`.
#[test]
fn escalation_skips_reused_zombie_and_foreign_pids() {
    let targets = [
        t(10, false, None),
        t(11, false, None),
        t(12, false, None),
        t(13, false, None),
    ];
    let os = FakeOs::with(&targets);
    {
        let mut procs = os.procs.borrow_mut();
        procs.insert(11, (1, ProcState::Alive)); // start time changed: reused
        procs.insert(12, (targets[2].start_secs, ProcState::Gone)); // zombie
        procs.insert(13, (targets[3].start_secs, ProcState::NotOwned)); // other uid
    }
    assert_eq!(escalate(&os, &targets), 1);
    assert_eq!(*os.kills.borrow(), vec![(10, Signal::Kill)]);
}

/// AC-2: `canon` resolves symlinks and the Data-volume firmlink form.
#[cfg(target_os = "macos")]
#[test]
fn canon_paths() {
    let dir = std::env::temp_dir().join(format!("bb-quit-canon-{}", std::process::id()));
    let real = dir.join("Real.app");
    std::fs::create_dir_all(&real).unwrap();
    let link = dir.join("Link.app");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert_eq!(canon(&link), canon(&real));
    assert!(gui_match("bundle:x", &real, None, Some(&link)));
    assert_eq!(
        canon(&p("/System/Volumes/Data/nonexistent-bb/X.app")),
        p("/nonexistent-bb/X.app")
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(gui_match(
        "com.google.chrome",
        &real,
        Some("com.google.Chrome"),
        None
    ));
    assert!(!gui_match(
        "com.google.chrome",
        &real,
        Some("com.apple.dock.extra"),
        None
    ));
    assert!(!gui_match("bundle:x", &real, None, None));
}

/// AC-3: the target filter over injected `proc_pidinfo` results.
#[cfg(target_os = "macos")]
#[test]
fn target_filter() {
    let info = |status, start, uid| {
        Some(BsdInfo {
            status,
            start_secs: start,
            uid,
        })
    };
    assert_eq!(filter(info(2, 50, 501), 50, 501), ProcState::Alive);
    assert_eq!(filter(info(2, 50, 0), 50, 501), ProcState::NotOwned);
    assert_eq!(filter(info(2, 51, 501), 50, 501), ProcState::Gone);
    assert_eq!(filter(info(libc::SZOMB, 50, 501), 50, 501), ProcState::Gone);
    assert_eq!(filter(None, 50, 501), ProcState::Gone);
}

/// AC-3: the real call on our own pid and on a missing one.
#[cfg(target_os = "macos")]
#[test]
fn bsd_info_of_own_and_missing_pid() {
    use super::os::{SysProcs, bsd_info};
    let me = std::process::id() as i32;
    let info = bsd_info(me).expect("own bsd info");
    // SAFETY: getuid has no preconditions.
    assert_eq!(info.uid, unsafe { libc::getuid() });
    assert_eq!(SysProcs.state(me, info.start_secs), ProcState::Alive);
    assert_eq!(SysProcs.state(me, info.start_secs + 1), ProcState::Gone);
    assert_eq!(bsd_info(999_999), None);
    assert_eq!(SysProcs.state(1, 0), ProcState::NotOwned);
}

/// Code review fix (§3.6 step 4): a main-thread job that starts after the
/// timeout does nothing, so `MainThreadTimeout` means no AppKit call.
#[test]
fn late_main_thread_job_acts_on_nothing() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    type Queued = Box<dyn FnOnce() + Send>;
    let acted = Arc::new(AtomicUsize::new(0));
    let parked: Arc<Mutex<Option<Queued>>> = Arc::default();
    let job = {
        let acted = Arc::clone(&acted);
        move || acted.fetch_add(1, Ordering::SeqCst)
    };
    let slot = Arc::clone(&parked);
    let r = run_gated(
        move |f| {
            *slot.lock().unwrap() = Some(f);
            Ok(())
        },
        job,
        Duration::from_millis(10),
    );
    assert_eq!(r.unwrap_err(), MainThreadTimeout);
    // The main thread frees up and runs the queued closure: no action.
    (parked.lock().unwrap().take().unwrap())();
    assert_eq!(acted.load(Ordering::SeqCst), 0);

    // A job that runs in time answers.
    let r = run_gated(
        |f| {
            f();
            Ok(())
        },
        || 7,
        Duration::from_millis(10),
    );
    assert_eq!(r, Ok(7));
    // A job that started in time but outlasts the wait is waited for.
    let r = run_gated(
        |f| {
            std::thread::spawn(f);
            Ok(())
        },
        || {
            std::thread::sleep(Duration::from_millis(50));
            8
        },
        Duration::from_millis(1),
    );
    // Either it started before the timeout (Ok) or it was cancelled (Err);
    // never a late action after an Err.
    assert!(matches!(r, Ok(8) | Err(MainThreadTimeout)));
    // A queue that fails is a timeout.
    let r = run_gated(|_| Err(MainThreadTimeout), || 9, Duration::from_millis(10));
    assert_eq!(r, Err(MainThreadTimeout));
}
