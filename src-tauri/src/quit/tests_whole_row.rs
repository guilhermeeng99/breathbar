//! SPEC-0032 AC-10: on Windows and Linux a request covers every process of its
//! row, and nothing that is not in the row any more. A process gets a row of its
//! own when its window opens.

use std::time::Instant;

use super::machine::FORCE_AFTER;
use super::os::ProcState;
use super::os::Signal::{Kill, Term};
use super::test_panel::{Panel, proc_};
use super::{QuitError, QuitOutcome, QuitPhase};
use crate::processes::ProcUsage;

const KEY: &str = "exe:c:\\games\\starter\\starter.exe";

fn process(pid: i32, ppid: i32, window: bool) -> ProcUsage {
    ProcUsage {
        via_host: false,
        ..proc_(pid, ppid, window)
    }
}

/// A starter of games (10), whose window is its helper's (11), and a game (12)
/// that has no window yet.
fn starter() -> Panel {
    let mut panel = Panel::new(
        KEY,
        vec![
            process(10, 1, false),
            process(11, 10, true),
            process(12, 10, false),
        ],
    );
    panel.os.gui = [11].into();
    panel
}

/// The first request went out, and 5 s have passed.
fn asked(panel: &Panel) -> Instant {
    let now = Instant::now();
    panel.show(now);
    let done = panel.quit_at(panel.seq(), false, now).unwrap();
    assert_eq!(done.outcome, QuitOutcome::Sent);
    now + FORCE_AFTER
}

/// The window of the game opened: it has a row of its own.
fn game_opens(panel: &Panel) {
    let left = vec![process(10, 1, false), process(11, 10, true)];
    panel.sample_with(left, vec![process(12, 10, true)]);
}

/// The second question is about the starter: "anything unsaved in it".
#[test]
fn a_force_leaves_a_program_that_has_its_own_row_now() {
    // The click can come before the panel has shown the new data.
    for shown in [false, true] {
        let panel = starter();
        let at5 = asked(&panel);
        assert_eq!(panel.phase(at5), Some(QuitPhase::StillRunning));
        game_opens(&panel);
        if shown {
            panel.show(at5);
        }
        panel.quit_at(None, true, at5).unwrap();
        assert_eq!(panel.kills(), [(10, Kill), (11, Kill)], "{shown}");
        // The starter has closed, whatever the game does, also in its row again.
        panel.sample(vec![process(12, 10, false)]);
        assert_eq!(panel.phase(at5), Some(QuitPhase::Done), "{shown}");
    }
}

/// The starter closes when it is asked: nobody waits for the game.
#[test]
fn a_program_with_its_own_row_is_not_still_running_here() {
    let panel = starter();
    let at5 = asked(&panel);
    game_opens(&panel);
    panel.os.exit(10);
    panel.os.exit(11);
    let row = panel.show(at5).expect("the data is older than the exit");
    assert_eq!(row.quit, Some(crate::panel_dto::apps::QuitPhaseDto::Done));
    assert!(panel.kills().is_empty());
}

/// The window opened after the snapshot on screen: nobody confirmed that.
#[test]
fn a_window_that_opened_since_is_not_asked() {
    for sampled in [false, true] {
        let mut panel = starter();
        let now = Instant::now();
        assert!(panel.show(now).expect("the row").quit_asks_app);
        panel.os.gui = [11, 12].into();
        if sampled {
            game_opens(&panel);
        }
        panel.quit_at(panel.seq(), false, now).unwrap();
        assert_eq!(panel.os.jobs.borrow()[0].pids, [11], "{sampled}");
        assert!(panel.kills().is_empty());
    }
}

/// Steam: the window is a helper's. It closes, and Steam stays near the clock.
#[test]
fn closed_means_that_every_process_is_gone() {
    let mut panel = starter();
    panel.os.gui_exits = true;
    let at5 = asked(&panel);
    assert_eq!(panel.phase(at5), Some(QuitPhase::StillRunning));
    panel.quit_at(None, true, at5).unwrap();
    assert_eq!(panel.kills(), [(10, Kill), (12, Kill)]);
    assert_eq!(panel.phase(at5), Some(QuitPhase::Done));
}

/// The list named both. A window opened since, so nothing is ended, but the one
/// without a window is still part of the request.
#[test]
fn a_list_with_one_window_is_done_when_all_of_it_is_gone() {
    let both = vec![process(20, 1, false), process(21, 20, false)];
    let mut panel = Panel::new(KEY, both);
    panel.os.gui = [20].into();
    panel.os.gui_exits = true;
    let at5 = asked(&panel);
    assert!(panel.kills().is_empty());
    assert_eq!(panel.phase(at5), Some(QuitPhase::StillRunning));
    panel.quit_at(None, true, at5).unwrap();
    assert_eq!(panel.kills(), [(21, Kill)]);
}

/// It closed its window and went back behind the program that started it.
/// Nobody confirmed anything about that row, and it has not closed either.
#[test]
fn an_app_that_moved_to_another_row_is_left_alone_and_not_closed() {
    let mut panel = Panel::new(KEY, vec![process(20, 1, true)]);
    panel.os.gui = [20].into();
    let at5 = asked(&panel);
    assert!(
        panel.show_all(at5).quit_running.is_empty(),
        "it has its row"
    );
    panel.sample_with(Vec::new(), vec![process(1, 0, true), process(20, 1, false)]);
    // Without this the panel would say "has closed" about a row that left it.
    assert_eq!(panel.show_all(at5).quit_running, [KEY]);
    assert_eq!(panel.phase(at5), Some(QuitPhase::StillRunning));
    assert_eq!(panel.quit_at(None, true, at5), Err(QuitError::Failed));
    assert!(panel.kills().is_empty());
    panel.os.exit(20);
    assert!(panel.show_all(at5).quit_running.is_empty());
}

/// The confirmation was open when the row went away. It is still on screen.
#[test]
fn a_row_that_is_gone_has_closed_only_if_its_processes_have() {
    for ended in [true, false] {
        let panel = starter();
        let now = Instant::now();
        panel.show(now);
        panel.sample(Vec::new());
        assert!(panel.show(now).is_none());
        if ended {
            [10, 11, 12].into_iter().for_each(|pid| panel.os.exit(pid));
        }
        let answer = panel.quit_at(panel.seq(), false, now).map(|e| e.outcome);
        let want = if ended {
            Ok(QuitOutcome::Gone)
        } else {
            Err(QuitError::Failed)
        };
        assert_eq!(answer, want);
        assert_eq!(panel.os.actions(), 0);
    }
}

/// Another user's, or a call that failed: nobody knows that it is gone.
#[test]
fn what_cannot_be_read_has_not_closed() {
    let refuse = |panel: &Panel, pid: i32| {
        let start = process(pid, 0, false).start_secs;
        let refused = (start, ProcState::NotOwned);
        panel.os.procs.borrow_mut().insert(pid, refused);
    };
    let before = Panel::new(KEY, vec![process(20, 1, false), process(21, 20, false)]);
    refuse(&before, 21);
    let at5 = asked(&before);
    assert_eq!(before.kills(), [(20, Term)]);
    assert_eq!(before.phase(at5), Some(QuitPhase::StillRunning));
    assert_eq!(before.quit_at(None, true, at5), Err(QuitError::NotOwned));

    let mut after = starter();
    after.os.gui_exits = true;
    let at5 = asked(&after);
    after.os.exit(10);
    refuse(&after, 12);
    assert_eq!(after.phase(at5), Some(QuitPhase::StillRunning));
}

/// Named in the list, but the newest data has it in no row.
#[test]
fn a_listed_process_without_a_row_is_not_ended_and_not_closed() {
    let panel = Panel::new(KEY, vec![process(20, 1, false), process(21, 20, false)]);
    let now = Instant::now();
    panel.show(now);
    panel.sample(vec![process(20, 1, false)]);
    panel.quit_at(panel.seq(), false, now).unwrap();
    assert_eq!(panel.kills(), [(20, Term)]);
    let at5 = now + FORCE_AFTER;
    assert_eq!(panel.phase(at5), Some(QuitPhase::StillRunning));
    assert_eq!(panel.quit_at(None, true, at5), Err(QuitError::Failed));
}
