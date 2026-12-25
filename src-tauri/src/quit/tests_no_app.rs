//! SPEC-0014 AC-20: rows whose predicted app AppKit does not find (§3.5
//! "Rows with no app"), from the process rows to the signals.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use super::machine::FORCE_AFTER;
use super::os::{ProcState, Signal};
use super::tests::{FakeOs, ctx, t};
use super::{Executed, QuitError, QuitInputs, QuitOutcome, QuitPhase, QuitTracker};
use super::{execute, row_info, view_with};
use crate::health::tests::{app, ok_sample, snapshot};
use crate::panel_dto::apps::{self, AppRowDto, AppsDto};
use crate::processes::{AppUsage, ProcUsage};
use crate::state::{AppState, SharedAppState};

const KEY: &str = "org.python.python";

/// One process of the row; its start time is the one `t` and `FakeOs` use.
fn proc_(pid: i32, ppid: i32, main_exe: bool) -> ProcUsage {
    ProcUsage {
        pid,
        name: if main_exe { "Python" } else { "git" }.into(),
        memory_bytes: 1,
        cpu_pct: 0.0,
        start_secs: t(pid, true, None).start_secs,
        via_host: true,
        ppid: Some(ppid),
        main_exe,
    }
}

/// Homebrew's Python run from a terminal (pid 9): the executable is
/// `Python.app/Contents/MacOS/Python`, so each pid predicts an app.
fn python_row(processes: Vec<ProcUsage>) -> AppUsage {
    let mut row = app(KEY, "Python", 0, 1, 0.0);
    row.bundle_path = Some(PathBuf::from("/opt/homebrew/x/Python.app"));
    row.pids = processes.iter().map(|p| p.pid).collect();
    row.processes = processes;
    row
}

struct Fixture {
    os: FakeOs,
    tracker: QuitTracker,
    state: SharedAppState,
}

impl Fixture {
    fn new(processes: Vec<ProcUsage>) -> Self {
        let targets: Vec<_> = processes.iter().map(super::Target::from).collect();
        let os = FakeOs::with(&targets);
        // Not in the row: nothing may ever signal it.
        os.procs.borrow_mut().insert(77, (1_077, ProcState::Alive));
        let processes = Some(snapshot(Instant::now(), vec![python_row(processes)]));
        Self {
            os,
            tracker: QuitTracker::default(),
            state: Mutex::new(AppState {
                processes,
                ..AppState::default()
            }),
        }
    }

    /// What the panel shows next: `panel_feed::quit_inputs` and `build`.
    fn next_snapshot(&self, now: Instant) -> AppRowDto {
        let quit = QuitInputs {
            phases: view_with(&self.tracker, &self.os, now),
            no_app: self.tracker.publish_no_app(),
            deny: ctx(),
        };
        let guard = crate::state::lock(&self.state);
        match apps::build(&ok_sample(), guard.processes.as_ref(), false, &quit) {
            AppsDto::Ready(mut top) => top.rows.remove(0),
            other => panic!("{other:?}"),
        }
    }

    /// `run`, without Tauri.
    fn quit(&self, force: bool, now: Instant) -> Result<Executed, QuitError> {
        let row = row_info(&self.state, &self.tracker, KEY);
        execute(&self.os, &self.tracker, row, &ctx(), force, now)
    }

    fn kills(&self) -> Vec<(i32, Signal)> {
        self.os.kills.borrow().clone()
    }
}

/// The gap: every quit failed, and the force was never offered.
#[test]
fn second_confirmation_lists_and_ends_the_processes() {
    let mut f = Fixture::new(vec![proc_(20, 9, true), proc_(21, 20, true)]);
    f.os.traps_term = [20, 21].into();
    let t0 = Instant::now();
    let first = f.next_snapshot(t0);
    assert!(first.quit_asks_app, "predicted from the executable path");
    assert_eq!(f.quit(false, t0), Err(QuitError::NoApp));
    assert!(f.kills().is_empty());

    let second = f.next_snapshot(t0);
    assert!(
        !second.quit_asks_app,
        "the confirmation lists the processes"
    );
    assert_eq!((second.quit, second.can_quit), (None, true));
    let listed: Vec<i32> = second.processes.iter().map(|p| p.pid).collect();
    assert_eq!((second.process_count, listed), (2, vec![20, 21]));
    assert_eq!(f.quit(false, t0).unwrap().outcome, QuitOutcome::Sent);
    assert_eq!(f.kills(), [(20, Signal::Term), (21, Signal::Term)]);

    let at5 = t0 + FORCE_AFTER;
    let phases = view_with(&f.tracker, &f.os, at5);
    assert_eq!(phases.get(KEY), Some(&QuitPhase::StillRunning));
    assert_eq!(f.quit(true, at5).unwrap().outcome, QuitOutcome::Sent);
    assert_eq!(f.kills()[2..], [(20, Signal::Kill), (21, Signal::Kill)]);
    let phases = view_with(&f.tracker, &f.os, at5);
    assert_eq!(phases.get(KEY), Some(&QuitPhase::Done));
}

/// The safety rule: until a snapshot has said so, the panel still shows the
/// app copy, so another request signals nothing, however often it is sent.
#[test]
fn nothing_is_signalled_before_a_snapshot_lists_it() {
    let f = Fixture::new(vec![proc_(20, 9, true), proc_(21, 20, true)]);
    let now = Instant::now();
    f.next_snapshot(now);
    for _ in 0..3 {
        assert_eq!(f.quit(false, now), Err(QuitError::NoApp));
    }
    assert_eq!(f.quit(true, now), Err(QuitError::TooEarly));
    assert!(f.kills().is_empty());
}

/// The confirmation named one terminal tool next to the app copy: only that
/// one is signalled, and the next confirmation lists what is left.
#[test]
fn a_row_with_a_shown_process_is_marked_too() {
    let f = Fixture::new(vec![proc_(20, 9, true), proc_(30, 9, false)]);
    let now = Instant::now();
    let first = f.next_snapshot(now);
    assert_eq!(first.quit_extra[0].pid, 30);
    assert_eq!(f.quit(false, now).unwrap().outcome, QuitOutcome::Sent);
    assert_eq!(f.kills(), [(30, Signal::Term)]);
    let next = f.next_snapshot(now);
    assert!(!next.quit_asks_app);
    assert_eq!(next.quit_extra_count, 0);
}

/// The script opened a window since: the app is asked, no process is
/// signalled, and the row goes back to the app copy.
#[test]
fn an_app_found_later_is_asked_and_clears_the_mark() {
    let mut f = Fixture::new(vec![proc_(20, 9, true), proc_(21, 20, false)]);
    let now = Instant::now();
    f.next_snapshot(now);
    assert_eq!(f.quit(false, now), Err(QuitError::NoApp));
    assert!(!f.next_snapshot(now).quit_asks_app);
    f.os.gui = [20].into();
    assert_eq!(f.quit(false, now).unwrap().outcome, QuitOutcome::Sent);
    assert!(f.kills().is_empty(), "terminate() only");
    assert!(f.next_snapshot(now).quit_asks_app);
}

/// No answer from the main thread is not "no app".
#[test]
fn a_timeout_marks_nothing() {
    let mut f = Fixture::new(vec![proc_(20, 9, true)]);
    f.os.timeout = true;
    let now = Instant::now();
    assert_eq!(f.quit(false, now), Err(QuitError::Failed));
    assert!(f.next_snapshot(now).quit_asks_app);
}
