//! SPEC-0032 AC-9 and AC-10 on a real Linux. The tests signal only programs
//! that they started: `sleep`.

use std::collections::HashSet;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::deny::DenyContext;
use super::machine::FORCE_AFTER;
use super::os::{
    GuiJob, GuiOutcome, KillResult, MainThreadTimeout, Opened, ProcOs, ProcState, QuitOs, Signal,
    SysProcs, ask_windows,
};
use super::plan::Target;
use super::whole_row::WholeRow;
use super::{QuitError, QuitOutcome, QuitPhase, QuitTracker, RowInfo, execute, view_with};
use crate::test_child::{Started, wait_for};

const KEY: &str = "exe:/usr/bin/sleep";

fn start() -> Started {
    let mut command = Command::new("sleep");
    command.arg("120").stdout(Stdio::null());
    Started(command.spawn().expect("a child"))
}

/// The start ticks by a way of the test's own: field 22 of `stat`. The name in
/// field 2 can have spaces, so the fields are counted after the last `)`.
fn started(pid: i32) -> Option<u64> {
    let stat = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
    let stat = String::from_utf8_lossy(&stat).into_owned();
    let (_, fields) = stat.rsplit_once(") ")?;
    fields.split(' ').nth(19)?.parse().ok()
}

fn target(child: &Started) -> Target {
    Target {
        pid: child.pid(),
        start_secs: started(child.pid()).expect("the start of a child"),
        via_host: false,
        ppid: None,
    }
}

/// The real pid: a made-up one could be the pid of a child.
fn ctx() -> DenyContext {
    DenyContext {
        self_key: super::tests::SELF_KEY.into(),
        self_pid: std::process::id().cast_signed(),
    }
}

/// `AppOs` without the app.
#[derive(Default)]
struct RealOs(Opened);

impl ProcOs for RealOs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        self.0.state(pid, start_secs)
    }

    fn kill(&self, pid: i32, signal: Signal) -> KillResult {
        self.0.kill(pid, signal)
    }
}

impl QuitOs for RealOs {
    fn gui(&self, job: GuiJob) -> Result<GuiOutcome, MainThreadTimeout> {
        ask_windows(&job)
    }
}

fn row(targets: Vec<Target>, asks_app: bool) -> RowInfo {
    let pids: HashSet<i32> = targets.iter().map(|t| t.pid).collect();
    RowInfo {
        key: KEY.into(),
        own_row: false,
        bundle_path: Some(PathBuf::from("/usr/bin/sleep")),
        targets,
        shown: Some(pids.clone()),
        gui_predicted: asks_app,
        whole: Some(WholeRow {
            itself: pids.clone(),
            windows: pids,
            left: Vec::new(),
        }),
    }
}

/// The signal that ended it.
fn ended_by(child: &mut Started) -> Option<i32> {
    wait_for("end", || child.0.try_wait().expect("a state")).signal()
}

/// AC-9.
#[test]
#[ignore = "real computer: CI"]
fn ends_own_child() {
    for (signal, number) in [(Signal::Term, libc::SIGTERM), (Signal::Kill, libc::SIGKILL)] {
        let mut child = start();
        let t = target(&child);
        assert_eq!(SysProcs.state(t.pid, t.start_secs), ProcState::Alive);
        let os = Opened::default();
        assert_eq!(os.state(t.pid, t.start_secs), ProcState::Alive);
        assert_eq!(os.kill(t.pid, signal), KillResult::Delivered);
        // Nobody has read its exit status, so it is a zombie, with its files.
        wait_for("zombie", || {
            (SysProcs.state(t.pid, t.start_secs) == ProcState::Gone).then_some(())
        });
        assert!(started(t.pid).is_some(), "still in /proc");
        assert_eq!(ended_by(&mut child), Some(number));
        assert_eq!(os.kill(t.pid, signal), KillResult::Gone);
        assert_eq!(os.state(t.pid, t.start_secs), ProcState::Gone);
    }
}

/// AC-9: the pid of a listed process that another one has now.
#[test]
#[ignore = "real computer: CI"]
fn other_start_is_gone() {
    let mut child = start();
    let t = target(&child);
    let os = Opened::default();
    for other in [t.start_secs + 1, t.start_secs - 1, 0] {
        assert_eq!(os.state(t.pid, other), ProcState::Gone);
        assert_eq!(os.kill(t.pid, Signal::Kill), KillResult::NotOwned);
    }
    // Also after a "yes": the last answer counts.
    assert_eq!(os.state(t.pid, t.start_secs), ProcState::Alive);
    assert_eq!(os.state(t.pid, t.start_secs + 1), ProcState::Gone);
    assert_eq!(os.kill(t.pid, Signal::Kill), KillResult::NotOwned);
    assert!(child.runs());
}

/// AC-9.
#[test]
#[ignore = "real computer: CI"]
fn unopened_pid_is_refused() {
    let mut child = start();
    let t = target(&child);
    let os = Opened::default();
    for signal in [Signal::Term, Signal::Kill] {
        assert_eq!(os.kill(t.pid, signal), KillResult::NotOwned);
        assert_eq!(SysProcs.kill(t.pid, signal), KillResult::NotOwned);
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(child.runs());
}

/// AC-9: no process of root is ever `Alive` here, with its true start.
#[test]
#[ignore = "real computer: CI"]
fn system_processes_are_not_ours() {
    use std::os::unix::fs::MetadataExt;
    assert_eq!(
        SysProcs.state(1, started(1).unwrap_or(0)),
        ProcState::NotOwned
    );
    let mut asked = 0;
    for entry in std::fs::read_dir("/proc").expect("/proc").flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        // The files of a kernel thread or a service belong to root.
        if entry.metadata().is_ok_and(|m| m.uid() == 0)
            && entry.path().join("status").exists()
            && let Some(start) = started(pid)
        {
            let state = SysProcs.state(pid, start);
            // A program of ours that hides itself also has files of root.
            let ours = std::fs::read_to_string(format!("/proc/{pid}/status"))
                .is_ok_and(|text| !text.contains("\nUid:\t0\t"));
            assert!(ours || state != ProcState::Alive);
            asked += usize::from(!ours);
        }
    }
    println!("processes of root: {asked} asked, none can be ended");
    assert!(asked > 5);
}

/// AC-10: with no window the listed process gets a signal, and only that one.
#[test]
#[ignore = "real computer: CI"]
fn a_listed_process_gets_the_signal() {
    let (mut child, mut other) = (start(), start());
    let (os, tracker, now) = (RealOs::default(), QuitTracker::default(), Instant::now());
    let listed = row(vec![target(&child)], false);
    let done = execute(&os, &tracker, Some(listed), &ctx(), false, now).expect("signalled");
    assert_eq!(done.outcome, QuitOutcome::Sent);
    assert_eq!(ended_by(&mut child), Some(libc::SIGTERM));
    let phase = view_with(&tracker, &SysProcs, now).get(KEY).copied();
    assert_eq!(phase, Some(QuitPhase::Done));
    // The panel promised a window that is not there: nothing is touched.
    let promised = row(vec![target(&other)], true);
    let done = execute(
        &os,
        &QuitTracker::default(),
        Some(promised),
        &ctx(),
        false,
        now,
    );
    assert_eq!(done, Err(QuitError::NoApp));
    assert!(other.runs());
}

/// AC-10: `SIGKILL` only after the second question. A stopped process does not
/// answer `SIGTERM`, like a program that hangs. The force leaves the second one,
/// which is in another row by then, and the row has not closed while it runs.
#[test]
#[ignore = "real computer: CI"]
fn a_process_that_hangs_is_ended_by_the_force_only() {
    let (mut child, mut other) = (start(), start());
    let (t, moves) = (target(&child), target(&other));
    for pid in [t.pid, moves.pid] {
        // SAFETY: a signal to a child that this test has not waited for.
        assert_eq!(unsafe { libc::kill(pid, libc::SIGSTOP) }, 0);
    }
    let (tracker, now) = (QuitTracker::default(), Instant::now());
    let listed = Some(row(vec![t, moves], false));
    execute(&RealOs::default(), &tracker, listed, &ctx(), false, now).expect("signalled");
    std::thread::sleep(Duration::from_millis(500));
    assert!(child.runs() && other.runs());
    let at5 = now + FORCE_AFTER;
    let phase = || view_with(&tracker, &SysProcs, at5).get(KEY).copied();
    assert_eq!(phase(), Some(QuitPhase::StillRunning));
    let mut rest = row(vec![t], false);
    rest.whole.as_mut().expect("the row").left.push(moves);
    let done = execute(&RealOs::default(), &tracker, Some(rest), &ctx(), true, at5);
    assert!(done.expect("ended").escalate.is_empty());
    assert_eq!(ended_by(&mut child), Some(libc::SIGKILL));
    assert!(other.runs());
    assert_eq!(phase(), Some(QuitPhase::Forcing), "one still runs");
}
