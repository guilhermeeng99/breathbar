//! SPEC-0014 AC-23: a graceful request signals only what the panel named
//! (§3.5), although the process data in `AppState` can be newer.

use std::time::Instant;

use super::machine::FORCE_AFTER;
use super::os::Signal::{Kill, Term};
use super::test_panel::{Panel, proc_};
use super::{QuitError, QuitOutcome, QuitPhase};

/// The three kinds of row whose confirmation lists every process: a terminal
/// child, the tools of a closed app, and a program that AppKit has no app for.
/// Each lists pid 20 only, when it returns.
fn listing_rows(now: Instant) -> Vec<(&'static str, Panel)> {
    let own = Panel::new("own:exe:/opt/homebrew/bin/node", vec![proc_(20, 9, false)]);
    let tools = Panel::new("com.example.editor", vec![proc_(20, 9, false)]);
    let no_app = Panel::new("org.python.python", vec![proc_(20, 9, true)]);
    no_app.show(now);
    assert_eq!(no_app.quit(false, now), Err(QuitError::NoApp));
    let rows = vec![("own", own), ("tools", tools), ("no app", no_app)];
    for (kind, panel) in &rows {
        let row = panel.show(now).expect("the row");
        assert!(!row.quit_asks_app, "{kind}: lists its processes");
        assert_eq!(row.quit_shown, [(20, 1_020)], "{kind}");
    }
    rows
}

/// The review's finding: pid 50 started while the confirmation was open.
#[test]
fn a_process_that_joined_after_the_list_gets_no_signal() {
    let now = Instant::now();
    for (kind, mut panel) in listing_rows(now) {
        panel.os.traps_term = [20].into();
        let main_exe = kind == "no app";
        let both = vec![proc_(20, 9, main_exe), proc_(50, 20, main_exe)];
        panel.sample(both);
        assert_eq!(panel.quit(false, now).unwrap().outcome, QuitOutcome::Sent);
        assert_eq!(panel.kills(), [(20, Term)], "{kind}");
        // Nor by the force, although it is a child of a watched one.
        let at5 = now + FORCE_AFTER;
        assert_eq!(panel.phase(at5), Some(QuitPhase::StillRunning), "{kind}");
        assert_eq!(panel.quit(true, at5).unwrap().outcome, QuitOutcome::Sent);
        assert_eq!(panel.kills(), [(20, Term), (20, Kill)], "{kind}");
    }
}

/// Once a snapshot has listed it, it is a target.
#[test]
fn a_process_the_next_list_names_is_signalled() {
    let now = Instant::now();
    for (kind, panel) in listing_rows(now) {
        let main_exe = kind == "no app";
        panel.sample(vec![proc_(20, 9, main_exe), proc_(50, 9, main_exe)]);
        panel.show(now);
        panel.quit(false, now).unwrap();
        assert_eq!(panel.kills(), [(20, Term), (50, Term)], "{kind}");
    }
}

/// The same pid with another start time is another process.
#[test]
fn a_reused_pid_gets_no_signal() {
    let now = Instant::now();
    for (kind, panel) in listing_rows(now) {
        let mut reused = proc_(20, 9, kind == "no app");
        reused.start_secs += 60;
        panel.sample(vec![reused]);
        assert_eq!(panel.quit(false, now).unwrap().outcome, QuitOutcome::Gone);
        assert!(panel.kills().is_empty(), "{kind}");
    }
}

/// The app text named one terminal tool; another started since.
#[test]
fn a_new_tool_next_to_an_app_gets_no_signal() {
    let now = Instant::now();
    let app = |tools: &[i32]| {
        let tools = tools.iter().map(|&pid| proc_(pid, 9, false));
        std::iter::once(proc_(20, 1, true)).chain(tools).collect()
    };
    let mut panel = Panel::new("com.example.editor", app(&[30]));
    panel.os.gui = [20].into();
    let row = panel.show(now).expect("the row");
    assert!(row.quit_asks_app);
    assert_eq!(row.quit_shown, [(30, 1_030)]);
    panel.sample(app(&[30, 50]));
    assert_eq!(panel.quit(false, now).unwrap().outcome, QuitOutcome::Sent);
    // The app itself is asked by AppKit, as before.
    let asked = panel.os.jobs.borrow()[0].pids.clone();
    assert_eq!(asked, [20, 30, 50]);
    assert_eq!(panel.kills(), [(30, Term)]);
}

/// A row that is not in the panel has no list, not even an older one.
#[test]
fn a_row_that_left_the_panel_is_not_signalled() {
    let now = Instant::now();
    for (kind, panel) in listing_rows(now) {
        let back = vec![proc_(20, 9, kind == "no app")];
        panel.sample(Vec::new());
        assert!(panel.show(now).is_none());
        panel.sample(back);
        let before = panel.os.actions();
        assert_eq!(panel.quit(false, now), Err(QuitError::Failed), "{kind}");
        assert_eq!(panel.os.actions(), before, "{kind}: no OS call");
    }
}

/// The force is bound by the first request, so it still works then.
#[test]
fn a_force_works_for_a_row_that_left_the_panel() {
    let now = Instant::now();
    for (kind, mut panel) in listing_rows(now) {
        panel.os.traps_term = [20].into();
        panel.quit(false, now).unwrap();
        let back = vec![proc_(20, 9, kind == "no app")];
        panel.sample(Vec::new());
        panel.show(now);
        panel.sample(back);
        let at5 = now + FORCE_AFTER;
        assert_eq!(panel.quit(true, at5).unwrap().outcome, QuitOutcome::Sent);
        assert_eq!(panel.kills(), [(20, Term), (20, Kill)], "{kind}");
    }
}
