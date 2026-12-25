//! SPEC-0032 AC-10: a quit on Windows and Linux, with fake windows. There the
//! page names the snapshot that was on screen, no process has `via_host`, and
//! `main_exe` says that the process has a window. The rules are the same code
//! on every system, so these tests run everywhere.

use std::time::Instant;

use super::machine::FORCE_AFTER;
use super::os::Signal::{Kill, Term};
use super::test_panel::{Panel, proc_};
use super::{QuitError, QuitOutcome, QuitPhase};
use crate::processes::ProcUsage;

const KEY: &str = "exe:c:\\apps\\editor\\editor.exe";

fn process(pid: i32, ppid: i32, window: bool) -> ProcUsage {
    ProcUsage {
        via_host: false,
        ..proc_(pid, ppid, window)
    }
}

/// An editor with a window (20) and its helper (21).
fn editor() -> Panel {
    let mut panel = Panel::new(KEY, vec![process(20, 1, true), process(21, 20, false)]);
    panel.os.gui = [20].into();
    panel
}

/// The same row with no window anywhere: it lists both processes.
fn listed() -> Panel {
    Panel::new(KEY, vec![process(20, 1, false), process(21, 20, false)])
}

#[test]
fn a_row_with_a_window_is_asked_and_gets_no_signal() {
    let panel = editor();
    let now = Instant::now();
    assert!(panel.show(now).expect("the row").quit_asks_app);
    let done = panel.quit_at(panel.seq(), false, now).unwrap();
    assert_eq!(done.outcome, QuitOutcome::Sent);
    assert!(done.escalate.is_empty());
    let jobs = panel.os.jobs.borrow().clone();
    assert_eq!((jobs.len(), &jobs[0].pids), (1, &vec![20, 21]));
    assert!(!jobs[0].force);
    assert!(panel.kills().is_empty());
}

#[test]
fn a_window_that_is_gone_at_the_click_touches_nothing() {
    let mut panel = editor();
    let now = Instant::now();
    panel.show(now);
    panel.os.gui.clear();
    assert_eq!(
        panel.quit_at(panel.seq(), false, now),
        Err(QuitError::NoApp)
    );
    assert!(panel.kills().is_empty());
    // The next confirmation lists what will end, and only then it ends.
    let row = panel.show(now).expect("the row");
    assert!(!row.quit_asks_app);
    assert_eq!(row.quit_shown, [(20, 1_020), (21, 1_021)]);
    panel.quit_at(panel.seq(), false, now).unwrap();
    assert_eq!(panel.kills(), [(20, Term), (21, Term)]);
}

#[test]
fn a_row_without_a_window_signals_exactly_the_list() {
    let panel = listed();
    let now = Instant::now();
    let row = panel.show(now).expect("the row");
    assert!(!row.quit_asks_app);
    // 50 started after the list was drawn.
    panel.sample(vec![
        process(20, 1, false),
        process(21, 20, false),
        process(50, 20, false),
    ]);
    panel.quit_at(panel.seq(), false, now).unwrap();
    assert_eq!(panel.kills(), [(20, Term), (21, Term)]);
}

/// Gentler than the text said, never harsher.
#[test]
fn a_window_that_opened_after_the_list_is_only_asked() {
    let mut panel = listed();
    let now = Instant::now();
    assert!(!panel.show(now).expect("the row").quit_asks_app);
    panel.os.gui = [20].into();
    let done = panel.quit_at(panel.seq(), false, now).unwrap();
    assert_eq!(done.outcome, QuitOutcome::Sent);
    assert_eq!(panel.os.jobs.borrow().len(), 1);
    assert!(panel.kills().is_empty());
}

#[test]
fn a_force_ends_only_processes_of_the_first_request() {
    let mut panel = listed();
    panel.os.traps_term = [20, 21].into();
    let now = Instant::now();
    panel.show(now);
    panel.quit_at(panel.seq(), false, now).unwrap();
    // 50 joins the row, and its list, before the second confirmation.
    panel.sample(vec![
        process(20, 1, false),
        process(21, 20, false),
        process(50, 20, false),
    ]);
    let at5 = now + FORCE_AFTER;
    panel.show(at5);
    assert_eq!(panel.phase(at5), Some(QuitPhase::StillRunning));
    // A force needs no `seq`: the first request bounds it.
    let done = panel.quit_at(None, true, at5).unwrap();
    assert!(done.escalate.is_empty(), "ended directly");
    assert_eq!(
        panel.kills(),
        [(20, Term), (21, Term), (20, Kill), (21, Kill)]
    );
}

/// The click came just after a new snapshot arrived, and before it was drawn.
#[test]
fn an_older_seq_never_signals_a_process_only_a_newer_one_has() {
    let panel = Panel::new(KEY, vec![process(20, 1, false)]);
    let now = Instant::now();
    panel.show(now);
    let on_screen = panel.seq();
    panel.sample(vec![process(20, 1, false), process(50, 20, false)]);
    let newer = panel.show(now).expect("the row");
    assert_eq!(newer.quit_shown.len(), 2);
    panel.quit_at(on_screen, false, now).unwrap();
    assert_eq!(panel.kills(), [(20, Term)]);
}

/// "It will ask about unsaved work" was on screen, so nothing ends without
/// asking, although the newest snapshot already lists the processes.
#[test]
fn an_older_seq_that_promised_to_ask_ends_nothing() {
    let mut panel = editor();
    let now = Instant::now();
    assert!(panel.show(now).expect("the row").quit_asks_app);
    let on_screen = panel.seq();
    panel.os.gui.clear();
    panel.sample(vec![process(20, 1, false), process(21, 20, false)]);
    assert!(!panel.show(now).expect("the row").quit_asks_app);
    assert_eq!(panel.quit_at(on_screen, false, now), Err(QuitError::NoApp));
    assert!(panel.kills().is_empty());
}

#[test]
fn an_unknown_seq_touches_nothing_and_marks_nothing() {
    let now = Instant::now();
    for make in [editor, listed] {
        let panel = make();
        let first = panel.show(now).expect("the row").quit_asks_app;
        let first_seq = panel.seq();
        for _ in 0..3 {
            panel.show(now);
        }
        // Four are kept: the first one is still known.
        assert!(panel.tracker.shown_at(1, KEY).is_some());
        panel.show(now);
        assert_eq!(panel.tracker.shown_at(1, KEY), None);
        for seq in [None, Some(0), first_seq, Some(99)] {
            let answer = panel.quit_at(seq, false, now);
            assert_eq!(answer, Err(QuitError::NoApp), "{seq:?}");
        }
        assert_eq!(panel.os.actions(), 0);
        assert_eq!(panel.phase(now), None);
        // The row did not go on the list of rows with no app (§3.5).
        let next = panel.show(now).expect("the row").quit_asks_app;
        assert_eq!(next, first);
    }
}

/// Every window waits for its own dialog, or belongs to a stronger program.
#[test]
fn a_row_whose_windows_all_refuse_failed_and_is_asked_again() {
    let mut panel = editor();
    panel.os.refuses = true;
    let now = Instant::now();
    panel.show(now);
    assert_eq!(
        panel.quit_at(panel.seq(), false, now),
        Err(QuitError::Failed)
    );
    assert!(panel.kills().is_empty());
    assert!(panel.show(now).expect("the row").quit_asks_app);
}
