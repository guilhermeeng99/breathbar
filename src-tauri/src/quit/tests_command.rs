//! SPEC-0014 AC-4 (state machine) and AC-5/AC-6 (the command over a fake OS).

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::machine::{
    DONE_HOLD, Decision, EXPIRE, Entry, FORCE_AFTER, FORCE_GRACE, QuitPhase, decide, phase,
};
use super::os::Signal;
use super::plan::{self, Target};
use super::tests::{FakeOs, SELF_KEY, ctx, t};
use super::{QuitError, QuitOutcome, QuitTracker, RowInfo, execute, view_with};
use crate::processes::ProcUsage;

const MS: fn(u64) -> Duration = Duration::from_millis;

fn app_row(key: &str, targets: &[Target], shown: &[i32]) -> RowInfo {
    RowInfo {
        key: key.into(),
        own_row: false,
        bundle_path: Some(PathBuf::from("/Applications/X.app")),
        targets: targets.to_vec(),
        shown: Some(shown.iter().copied().collect()),
        gui_predicted: true,
        whole: None,
    }
}

fn own_row(targets: &[Target]) -> RowInfo {
    RowInfo {
        key: "own:exe:/opt/homebrew/bin/node".into(),
        own_row: true,
        bundle_path: None,
        targets: targets.to_vec(),
        shown: Some(targets.iter().map(|t| t.pid).collect()),
        gui_predicted: false,
        whole: None,
    }
}

fn phase_of(tracker: &QuitTracker, os: &FakeOs, key: &str, now: Instant) -> Option<QuitPhase> {
    view_with(tracker, os, now).get(key).copied()
}

/// AC-4: the pure phase function.
#[test]
fn phases_over_time() {
    let t0 = Instant::now();
    let mut e = Entry::new(vec![t(10, false, None)], vec![10], t0);
    assert_eq!(phase(&mut e, 1, t0), Some(QuitPhase::Quitting));
    assert_eq!(phase(&mut e, 1, t0 + MS(4_990)), Some(QuitPhase::Quitting));
    assert_eq!(
        phase(&mut e, 1, t0 + FORCE_AFTER),
        Some(QuitPhase::StillRunning)
    );
    assert_eq!(phase(&mut e, 1, t0 + EXPIRE), None, "expired");
    let t1 = t0 + Duration::from_secs(6);
    e.forced_at = Some(t1);
    assert_eq!(phase(&mut e, 1, t1 + MS(4_999)), Some(QuitPhase::Forcing));
    assert_eq!(phase(&mut e, 1, t1 + FORCE_GRACE), Some(QuitPhase::Failed));
    assert_eq!(phase(&mut e, 1, t1 + EXPIRE), None);
    let t2 = t1 + Duration::from_secs(7);
    assert_eq!(phase(&mut e, 0, t2), Some(QuitPhase::Done));
    assert_eq!(
        phase(&mut e, 1, t2 + MS(9_999)),
        Some(QuitPhase::Done),
        "held"
    );
    assert_eq!(phase(&mut e, 0, t2 + DONE_HOLD), None, "removed");
}

#[test]
fn guards() {
    use QuitPhase::*;
    assert_eq!(decide(Some(Done), false), Decision::Gone);
    assert_eq!(decide(Some(Done), true), Decision::Gone);
    for p in [None, Some(Quitting), Some(Forcing)] {
        assert_eq!(decide(p, true), Decision::TooEarly, "{p:?}");
    }
    assert_eq!(decide(Some(StillRunning), true), Decision::Proceed);
    assert_eq!(decide(Some(Failed), true), Decision::Proceed);
    assert_eq!(decide(Some(Quitting), false), Decision::Sent);
    assert_eq!(decide(Some(Forcing), false), Decision::Sent);
    assert_eq!(decide(Some(StillRunning), false), Decision::Proceed);
}

/// AC-5: denied and unknown keys make no OS call; the wire names.
#[test]
fn denied_and_unknown_make_no_os_call() {
    let targets = [t(10, false, None)];
    let os = FakeOs::with(&targets);
    let tr = QuitTracker::default();
    let now = Instant::now();
    let r = execute(&os, &tr, None, &ctx(), false, now);
    assert_eq!(r.unwrap_err(), QuitError::UnknownApp);
    let denied = if cfg!(target_os = "macos") {
        "com.apple.finder"
    } else {
        SELF_KEY
    };
    let finder = app_row(denied, &targets, &[]);
    assert_eq!(
        execute(&os, &tr, Some(finder), &ctx(), true, now).unwrap_err(),
        QuitError::Denied
    );
    assert_eq!(os.actions(), 0);
    let json = |v: &dyn erased::Ser| v.json();
    assert_eq!(json(&QuitError::Denied), "\"denied\"");
    assert_eq!(json(&QuitError::UnknownApp), "\"unknownApp\"");
    assert_eq!(json(&QuitError::NotOwned), "\"notOwned\"");
    assert_eq!(json(&QuitError::TooEarly), "\"tooEarly\"");
    assert_eq!(json(&QuitError::NoApp), "\"noApp\"");
    assert_eq!(json(&QuitError::Failed), "\"failed\"");
    assert_eq!(json(&QuitOutcome::Sent), "\"sent\"");
    assert_eq!(json(&QuitOutcome::Gone), "\"gone\"");
}

mod erased {
    pub trait Ser {
        fn json(&self) -> String;
    }
    impl<T: serde::Serialize> Ser for T {
        fn json(&self) -> String {
            serde_json::to_string(self).unwrap()
        }
    }
}

/// AC-2/AC-5: an own row of 3 pids: 3 SIGTERMs, no AppKit job; repeat in
/// `Quitting` acts once; force is too early until `StillRunning`.
#[test]
fn own_row_graceful_then_force() {
    let targets = [
        t(20, false, Some(5)),
        t(21, false, Some(5)),
        t(22, false, Some(5)),
    ];
    let mut os = FakeOs::with(&targets);
    os.traps_term = [20, 21, 22].into();
    let tr = QuitTracker::default();
    let t0 = Instant::now();
    let row = || Some(own_row(&targets));
    assert_eq!(
        execute(&os, &tr, row(), &ctx(), true, t0).unwrap_err(),
        QuitError::TooEarly,
        "idle"
    );
    assert_eq!(os.actions(), 0);
    let done = execute(&os, &tr, row(), &ctx(), false, t0).unwrap();
    assert_eq!(done.outcome, QuitOutcome::Sent);
    let sent: Vec<_> = os.kills.borrow().clone();
    assert_eq!(
        sent,
        vec![(20, Signal::Term), (21, Signal::Term), (22, Signal::Term)]
    );
    assert!(os.jobs.borrow().is_empty());
    let again = execute(&os, &tr, row(), &ctx(), false, t0 + MS(100)).unwrap();
    assert_eq!(again.outcome, QuitOutcome::Sent);
    assert_eq!(os.kills.borrow().len(), 3, "acted once");
    let r = execute(&os, &tr, row(), &ctx(), true, t0 + MS(4_990));
    assert_eq!(r.unwrap_err(), QuitError::TooEarly, "quitting");
    assert_eq!(os.kills.borrow().len(), 3);
    let at5 = t0 + FORCE_AFTER;
    assert_eq!(
        phase_of(&tr, &os, &row().unwrap().key, at5),
        Some(QuitPhase::StillRunning)
    );
    let forced = execute(&os, &tr, row(), &ctx(), true, at5).unwrap();
    assert_eq!(forced.outcome, QuitOutcome::Sent);
    assert!(forced.escalate.is_empty());
    assert_eq!(
        os.kills.borrow()[3..],
        [(20, Signal::Kill), (21, Signal::Kill), (22, Signal::Kill)]
    );
    let key = row().unwrap().key;
    assert_eq!(
        phase_of(&tr, &os, &key, at5 + MS(10)),
        Some(QuitPhase::Done)
    );
    let before = os.actions();
    let gone = execute(&os, &tr, row(), &ctx(), false, at5 + MS(20)).unwrap();
    assert_eq!(gone.outcome, QuitOutcome::Gone);
    assert_eq!(os.actions(), before, "a request in Done makes no OS call");
    assert_eq!(phase_of(&tr, &os, &key, at5 + MS(10) + DONE_HOLD), None);
}

/// AC-4/AC-6: a GUI app with a login-item helper (not gui, not via_extra) and
/// an unshown via_extra pid: only the GUI pid is watched, so the row reaches
/// `Done` while the helper runs; the unshown pid is never signalled.
#[test]
fn gui_app_with_outliving_helper() {
    let gui = t(10, false, Some(1));
    let helper = t(11, false, Some(1));
    let renderer = t(12, false, Some(10));
    let git = t(13, true, Some(99));
    let targets = [gui, helper, renderer, git];
    let mut os = FakeOs::with(&targets);
    os.gui = [10].into();
    os.traps_term = [10].into();
    let tr = QuitTracker::default();
    let t0 = Instant::now();
    let row = app_row("com.example.x", &targets, &[]);
    let r = execute(&os, &tr, Some(row.clone()), &ctx(), false, t0).unwrap();
    assert_eq!(r.outcome, QuitOutcome::Sent);
    assert_eq!(os.jobs.borrow()[0].pids, vec![10, 11, 12, 13]);
    assert!(
        os.kills.borrow().is_empty(),
        "git was not shown; helpers untouched"
    );
    // A pid that appeared later is not a force target.
    let mut later = row.clone();
    later.targets.push(t(14, false, Some(10)));
    os.procs
        .borrow_mut()
        .insert(14, (1_014, super::os::ProcState::Alive));
    let at5 = t0 + FORCE_AFTER;
    let f = execute(&os, &tr, Some(later), &ctx(), true, at5).unwrap();
    assert_eq!(f.escalate, vec![gui]);
    assert_eq!(
        *os.kills.borrow(),
        vec![(12, Signal::Kill)],
        "only the gui pid's child"
    );
    assert!(os.jobs.borrow()[1].force);
    assert_eq!(os.jobs.borrow()[1].pids, vec![10, 12]);
    // The GUI exits; the helper keeps running: Done, helper never signalled.
    os.exit(10);
    assert_eq!(
        phase_of(&tr, &os, &row.key, at5 + MS(10)),
        Some(QuitPhase::Done)
    );
    assert!(os.kills.borrow().iter().all(|(p, _)| *p != 11 && *p != 13));
}

/// AC-6: a shown via_extra pid gets SIGTERM next to `terminate()`.
#[test]
fn shown_via_extra_is_signalled() {
    let targets = [
        t(10, true, Some(9)),
        t(11, true, Some(10)),
        t(13, true, Some(9)),
    ];
    let mut os = FakeOs::with(&targets);
    os.gui = [10].into();
    os.gui_exits = true;
    let tr = QuitTracker::default();
    let now = Instant::now();
    let row = app_row("com.github.electron", &targets, &[13]);
    execute(&os, &tr, Some(row.clone()), &ctx(), false, now).unwrap();
    assert_eq!(*os.kills.borrow(), vec![(13, Signal::Term)]);
    assert_eq!(phase_of(&tr, &os, &row.key, now), Some(QuitPhase::Done));
}

#[test]
fn not_owned_gone_and_timeouts() {
    let targets = [t(10, false, None)];
    let tr = QuitTracker::default();
    let now = Instant::now();
    let os = FakeOs::with(&targets);
    os.procs
        .borrow_mut()
        .insert(10, (targets[0].start_secs, super::os::ProcState::NotOwned));
    let r = execute(&os, &tr, Some(own_row(&targets)), &ctx(), false, now);
    assert_eq!(r.unwrap_err(), QuitError::NotOwned);
    os.exit(10);
    let r = execute(&os, &tr, Some(own_row(&targets)), &ctx(), false, now).unwrap();
    assert_eq!(r.outcome, QuitOutcome::Gone);
    let mut os = FakeOs::with(&targets);
    os.timeout = true;
    let r = execute(
        &os,
        &tr,
        Some(app_row("com.x", &targets, &[])),
        &ctx(),
        false,
        now,
    );
    assert_eq!(r.unwrap_err(), QuitError::Failed);
    assert!(os.kills.borrow().is_empty());
}

/// Code review fix: the confirmation predicted a GUI pid (10) and listed only
/// 13, but AppKit finds no GUI instance: only 13 is signalled; with nothing
/// shown, nothing is signalled and the request fails.
#[test]
fn predicted_gui_missing_signals_only_shown() {
    let targets = [
        t(10, false, Some(1)),
        t(11, false, Some(10)),
        t(13, true, Some(99)),
    ];
    let os = FakeOs::with(&targets);
    let tr = QuitTracker::default();
    let now = Instant::now();
    let row = app_row("com.example.x", &targets, &[13]);
    let r = execute(&os, &tr, Some(row.clone()), &ctx(), false, now).unwrap();
    assert_eq!(r.outcome, QuitOutcome::Sent);
    assert_eq!(*os.kills.borrow(), vec![(13, Signal::Term)]);
    assert_eq!(phase_of(&tr, &os, &row.key, now), Some(QuitPhase::Done));

    let os = FakeOs::with(&targets);
    let tr = QuitTracker::default();
    let row = app_row("com.example.x", &targets, &[]);
    let r = execute(&os, &tr, Some(row.clone()), &ctx(), false, now);
    assert_eq!(r.unwrap_err(), QuitError::NoApp);
    assert!(os.kills.borrow().is_empty());
    assert_eq!(phase_of(&tr, &os, &row.key, now), None);
}

fn proc_(pid: i32, via_host: bool, main_exe: bool) -> ProcUsage {
    ProcUsage {
        pid,
        name: format!("p{pid}"),
        memory_bytes: 0,
        cpu_pct: 0.0,
        start_secs: 1_000 + pid as u64,
        via_host,
        ppid: Some(1),
        main_exe,
    }
}

/// AC-6: the pids that the confirmation named are the ones that may get a
/// signal: every one of the row when it has no app process to ask.
#[test]
fn shown_matches_the_confirmation() {
    let shown = |own, procs: &[ProcUsage]| -> HashSet<i32> {
        plan::shown(own, procs).iter().map(|p| p.pid).collect()
    };
    // An app row with its app: only the unrelated terminal tool is named.
    let app = [proc_(10, false, true), proc_(12, true, false)];
    assert_eq!(shown(false, &app), [12].into());
    // No main executable, and an own row: every process is named.
    let tools = [proc_(10, false, false), proc_(12, true, false)];
    assert_eq!(shown(false, &tools), [10, 12].into());
    assert_eq!(shown(true, &app), [10, 12].into());
    // AppKit finds a GUI pid that was not predicted: the tool the user saw in
    // the list is still ended, with no mismatch.
    let targets: Vec<Target> = tools.iter().map(Target::from).collect();
    let plan = plan::graceful(
        &targets,
        &[10].into(),
        &shown(false, &tools),
        plan::predicts_gui(false, &tools),
    );
    assert_eq!((plan.sigterm, plan.mismatch), (vec![12], 0));
}
