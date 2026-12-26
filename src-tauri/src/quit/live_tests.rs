//! SPEC-0014 AC-7: live checks on processes this test spawns itself.
//! `cargo test --locked -- --ignored quit::live`

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::machine::{FORCE_AFTER, QuitPhase};
use super::os::{
    GuiJob, GuiOutcome, KillResult, MainThreadTimeout, ProcOs, ProcState, QuitOs, Signal, SysProcs,
    bsd_info,
};
use super::plan::Target;
use super::tests::ctx;
use super::{QuitOutcome, QuitTracker, RowInfo, execute, view_with};

/// Real signals and filter; a fake main-thread classifier whose
/// "terminate()" is a `SIGTERM` to the pids named as GUI.
#[derive(Default)]
struct LiveOs {
    gui: HashSet<i32>,
    signalled: Mutex<Vec<i32>>,
}

impl ProcOs for LiveOs {
    fn state(&self, pid: i32, start_secs: u64) -> ProcState {
        SysProcs.state(pid, start_secs)
    }

    fn kill(&self, pid: i32, signal: Signal) -> KillResult {
        self.signalled.lock().unwrap().push(pid);
        SysProcs.kill(pid, signal)
    }
}

impl QuitOs for LiveOs {
    fn gui(&self, job: GuiJob) -> Result<GuiOutcome, MainThreadTimeout> {
        let gui: Vec<i32> = job
            .pids
            .iter()
            .copied()
            .filter(|p| self.gui.contains(p))
            .collect();
        let sig = if job.force {
            Signal::Kill
        } else {
            Signal::Term
        };
        let acted = gui
            .iter()
            .filter(|&&p| SysProcs.kill(p, sig) == KillResult::Delivered)
            .count();
        Ok(GuiOutcome { gui, acted })
    }
}

fn spawn(cmd: &str, args: &[&str]) -> (Child, Target) {
    let child = Command::new(cmd).args(args).spawn().expect("spawn");
    let pid = child.id() as i32;
    let start = bsd_info(pid).expect("bsd info").start_secs;
    let target = Target {
        pid,
        start_secs: start,
        via_host: false,
        ppid: Some(std::process::id() as i32),
    };
    (child, target)
}

/// Reaps `child` (a zombie counts as gone, but tidy up) within 3 s.
fn wait_gone(child: &mut Child) -> bool {
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        if child.try_wait().expect("try_wait").is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn own(key: &str, targets: Vec<Target>) -> RowInfo {
    RowInfo {
        key: key.into(),
        own_row: true,
        bundle_path: None,
        shown: Some(targets.iter().map(|t| t.pid).collect()),
        targets,
        gui_predicted: false,
        whole: None,
    }
}

#[test]
#[ignore = "agent check: spawns and signals its own sleep processes"]
fn live_graceful_ends_sleep() {
    let (mut child, target) = spawn("sleep", &["600"]);
    let (os, tr) = (LiveOs::default(), QuitTracker::default());
    let row = own("own:exe:/bin/sleep", vec![target]);
    let r = execute(&os, &tr, Some(row), &ctx(), false, Instant::now()).unwrap();
    assert_eq!(r.outcome, QuitOutcome::Sent);
    assert!(wait_gone(&mut child), "sleep ended by SIGTERM");
    let phases = view_with(&tr, &os, Instant::now());
    assert_eq!(phases.get("own:exe:/bin/sleep"), Some(&QuitPhase::Done));
}

#[test]
#[ignore = "agent check: spawns and signals its own shell"]
fn live_trapped_term_needs_force() {
    let script = "trap '' TERM; while :; do sleep 1; done";
    let (mut child, target) = spawn("sh", &["-c", script]);
    // Let the shell install its trap before the first signal.
    std::thread::sleep(Duration::from_millis(500));
    let (os, tr) = (LiveOs::default(), QuitTracker::default());
    let key = "own:exe:/bin/sh";
    let t0 = Instant::now();
    execute(&os, &tr, Some(own(key, vec![target])), &ctx(), false, t0).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        SysProcs.state(target.pid, target.start_secs),
        ProcState::Alive
    );
    let at5 = t0 + FORCE_AFTER;
    assert_eq!(
        view_with(&tr, &os, at5).get(key),
        Some(&QuitPhase::StillRunning)
    );
    let r = execute(&os, &tr, Some(own(key, vec![target])), &ctx(), true, at5).unwrap();
    assert_eq!(r.outcome, QuitOutcome::Sent);
    assert!(wait_gone(&mut child), "gone after force");
    assert_eq!(
        view_with(&tr, &os, at5 + Duration::from_secs(1)).get(key),
        Some(&QuitPhase::Done)
    );
}

#[test]
#[ignore = "agent check: spawns two sleeps; only the GUI one is ended"]
fn live_helper_outlives_the_gui() {
    let (mut gui, gui_t) = spawn("sleep", &["600"]);
    let (mut helper, helper_t) = spawn("sleep", &["600"]);
    let os = LiveOs {
        gui: [gui_t.pid].into(),
        ..LiveOs::default()
    };
    let tr = QuitTracker::default();
    let key = "com.example.fixture";
    let row = RowInfo {
        key: key.into(),
        own_row: false,
        bundle_path: Some(PathBuf::from("/Applications/Fixture.app")),
        targets: vec![gui_t, helper_t],
        shown: Some(HashSet::new()),
        gui_predicted: true,
        whole: None,
    };
    execute(&os, &tr, Some(row), &ctx(), false, Instant::now()).unwrap();
    assert!(wait_gone(&mut gui), "the gui pid ended");
    assert_eq!(
        view_with(&tr, &os, Instant::now()).get(key),
        Some(&QuitPhase::Done)
    );
    assert_eq!(
        SysProcs.state(helper_t.pid, helper_t.start_secs),
        ProcState::Alive
    );
    assert!(
        os.signalled.lock().unwrap().is_empty(),
        "the helper never got a signal"
    );
    helper.kill().expect("kill own helper");
    assert!(wait_gone(&mut helper));
}
