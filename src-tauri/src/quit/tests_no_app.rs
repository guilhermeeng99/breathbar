//! SPEC-0014 AC-20: rows whose predicted app AppKit does not find (§3.5
//! "Rows with no app"), from the process rows to the signals.

use std::time::Instant;

use super::machine::FORCE_AFTER;
use super::os::Signal;
use super::test_panel::{Panel, proc_};
use super::{QuitError, QuitOutcome, QuitPhase};
use crate::panel_dto::apps::AppRowDto;
use crate::processes::ProcUsage;

/// Homebrew's Python run from a terminal (pid 9): the executable is
/// `Python.app/Contents/MacOS/Python`, so each pid predicts an app.
fn python(processes: Vec<ProcUsage>) -> Panel {
    Panel::new("org.python.python", processes)
}

fn next_snapshot(p: &Panel, now: Instant) -> AppRowDto {
    p.show(now).expect("the row")
}

/// The gap: every quit failed, and the force was never offered.
#[test]
fn second_confirmation_lists_and_ends_the_processes() {
    let mut f = python(vec![proc_(20, 9, true), proc_(21, 20, true)]);
    f.os.traps_term = [20, 21].into();
    let t0 = Instant::now();
    let first = next_snapshot(&f, t0);
    assert!(first.quit_asks_app, "predicted from the executable path");
    assert_eq!(f.quit(false, t0), Err(QuitError::NoApp));
    assert!(f.kills().is_empty());

    let second = next_snapshot(&f, t0);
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
    assert_eq!(f.phase(at5), Some(QuitPhase::StillRunning));
    assert_eq!(f.quit(true, at5).unwrap().outcome, QuitOutcome::Sent);
    assert_eq!(f.kills()[2..], [(20, Signal::Kill), (21, Signal::Kill)]);
    assert_eq!(f.phase(at5), Some(QuitPhase::Done));
}

/// The safety rule: until a snapshot has said so, the panel still shows the
/// app copy, so another request signals nothing, however often it is sent.
#[test]
fn nothing_is_signalled_before_a_snapshot_lists_it() {
    let f = python(vec![proc_(20, 9, true), proc_(21, 20, true)]);
    let now = Instant::now();
    next_snapshot(&f, now);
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
    let f = python(vec![proc_(20, 9, true), proc_(30, 9, false)]);
    let now = Instant::now();
    let first = next_snapshot(&f, now);
    assert_eq!(first.quit_extra[0].pid, 30);
    assert_eq!(f.quit(false, now).unwrap().outcome, QuitOutcome::Sent);
    assert_eq!(f.kills(), [(30, Signal::Term)]);
    let next = next_snapshot(&f, now);
    assert!(!next.quit_asks_app);
    assert_eq!(next.quit_extra_count, 0);
}

/// The script opened a window since: the app is asked, no process is
/// signalled, and the row goes back to the app copy.
#[test]
fn an_app_found_later_is_asked_and_clears_the_mark() {
    let mut f = python(vec![proc_(20, 9, true), proc_(21, 20, false)]);
    let now = Instant::now();
    next_snapshot(&f, now);
    assert_eq!(f.quit(false, now), Err(QuitError::NoApp));
    assert!(!next_snapshot(&f, now).quit_asks_app);
    f.os.gui = [20].into();
    assert_eq!(f.quit(false, now).unwrap().outcome, QuitOutcome::Sent);
    assert!(f.kills().is_empty(), "terminate() only");
    assert!(next_snapshot(&f, now).quit_asks_app);
}

/// No answer from the main thread is not "no app".
#[test]
fn a_timeout_marks_nothing() {
    let mut f = python(vec![proc_(20, 9, true)]);
    f.os.timeout = true;
    let now = Instant::now();
    next_snapshot(&f, now);
    assert_eq!(f.quit(false, now), Err(QuitError::Failed));
    assert!(next_snapshot(&f, now).quit_asks_app);
}
