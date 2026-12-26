//! SPEC-0032 AC-9 and AC-10 on a real Windows. The tests end only programs that
//! they started: this test program itself, in another mode.

use std::collections::HashSet;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{FILETIME, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, PostQuitMessage,
    RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use super::deny::DenyContext;
use super::machine::FORCE_AFTER;
use super::os::{
    GuiJob, GuiOutcome, KillResult, MainThreadTimeout, Opened, ProcOs, ProcState, QuitOs, Signal,
    SysProcs, ask_windows,
};
use super::whole_row::WholeRow;
use super::{QuitError, QuitOutcome, QuitPhase, QuitTracker, RowInfo, execute, view_with};
use crate::quit::plan::Target;
use crate::test_child::{self, Started, wait_for};
use crate::top_windows;

const CHILD: &str = "quit::live_ci::child_program";
const KEY: &str = "exe:c:\\test\\child.exe";
/// What `TerminateProcess` gives the process as its exit code (`os_windows`).
const ENDED: i32 = 1;

/// No test of its own: what the others start.
#[test]
#[ignore = "real computer: CI"]
fn child_program() {
    match test_child::mode().as_deref() {
        Some("quiet") => std::thread::sleep(Duration::from_secs(120)),
        Some(mode) => show_windows(mode),
        None => {}
    }
}

/// `WM_CLOSE` is "no", like in an app that only hides near the clock.
unsafe extern "system" fn stays(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_CLOSE {
        return LRESULT(0);
    }
    // SAFETY: the values that Windows gave this procedure.
    unsafe { closes(hwnd, message, w, l) }
}

unsafe extern "system" fn closes(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_DESTROY {
        // SAFETY: no preconditions.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: the values that Windows gave this procedure.
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

/// One window that counts, and two that do not: a dialog and a palette.
fn show_windows(mode: &str) {
    let class = WNDCLASSW {
        lpfnWndProc: Some(if mode == "stays" { stays } else { closes }),
        lpszClassName: w!("BreathbarLiveTest"),
        ..Default::default()
    };
    // SAFETY: the name and the procedure live as long as the program.
    assert_ne!(unsafe { RegisterClassW(&class) }, 0);
    let window = |style, ex, owner| {
        // SAFETY: the class is registered; no other pointer is given.
        let made = unsafe {
            let title = PCWSTR(class.lpszClassName.0);
            let none = None;
            CreateWindowExW(
                ex, title, title, style, 0, 0, 200, 100, owner, none, None, None,
            )
        };
        made.expect("a window")
    };
    let main = window(WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0), None);
    window(WS_POPUP | WS_VISIBLE, WINDOW_EX_STYLE(0), Some(main));
    window(WS_POPUP | WS_VISIBLE, WS_EX_TOOLWINDOW, None);
    // SAFETY: a window of this thread. It is shown last, so whoever sees it sees
    // all of this. Disabled is what an open dialog makes of its owner.
    unsafe {
        let _ = EnableWindow(main, mode != "waits");
        let _ = ShowWindow(main, SW_SHOWNOACTIVATE);
    }
    let mut message = MSG::default();
    // SAFETY: `message` is valid for the calls.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: the message that Windows just gave.
        unsafe { DispatchMessageW(&message) };
    }
}

fn start(mode: &str) -> Started {
    let mut command = test_child::command(CHILD, mode);
    command.stdout(Stdio::null()).stderr(Stdio::null());
    Started(command.spawn().expect("a child"))
}

/// Starts a child and waits for its window.
fn start_with_window(mode: &str) -> Started {
    let child = start(mode);
    let windows = wait_for("window", || {
        let all = top_windows::try_list().expect("the windows");
        let theirs: Vec<_> = all.into_iter().filter(|w| w.pid == child.pid()).collect();
        (!theirs.is_empty()).then_some(theirs)
    });
    assert_eq!(windows.len(), 1, "the dialog and the palette do not count");
    child
}

/// The start value by a way of the test's own.
fn started(process: HANDLE) -> Option<u64> {
    let mut t = [FILETIME::default(); 4];
    let [created, exit, kernel, user] = &mut t;
    // SAFETY: the caller keeps the handle open; the four are valid for the call.
    unsafe { GetProcessTimes(process, created, exit, kernel, user) }.ok()?;
    Some(u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
}

fn target(child: &Started) -> Target {
    Target {
        pid: child.pid(),
        start_secs: started(HANDLE(child.0.as_raw_handle())).expect("the start of a child"),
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

/// A row as the panel showed it: with a window, or as a list.
fn row(targets: Vec<Target>, asks_app: bool) -> RowInfo {
    let pids: HashSet<i32> = targets.iter().map(|t| t.pid).collect();
    RowInfo {
        key: KEY.into(),
        own_row: false,
        bundle_path: Some(PathBuf::from("C:\\test\\child.exe")),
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

fn exit_code(child: &mut Started) -> i32 {
    let status = wait_for("end", || child.0.try_wait().expect("a state"));
    status.code().expect("an exit code")
}

/// AC-9.
#[test]
#[ignore = "real computer: CI"]
fn ends_own_child() {
    let mut child = start("quiet");
    let t = target(&child);
    assert_eq!(SysProcs.state(t.pid, t.start_secs), ProcState::Alive);
    let os = Opened::default();
    assert_eq!(os.state(t.pid, t.start_secs), ProcState::Alive);
    assert!(child.runs(), "asking does nothing");
    assert_eq!(os.kill(t.pid, Signal::Term), KillResult::Delivered);
    assert_eq!(exit_code(&mut child), ENDED);
    // Our handle still names it, although it has ended.
    assert_eq!(os.kill(t.pid, Signal::Kill), KillResult::Gone);
    assert_eq!(os.state(t.pid, t.start_secs), ProcState::Gone);
    assert_eq!(SysProcs.state(t.pid, t.start_secs), ProcState::Gone);
}

/// AC-9: the pid of a listed process that another one has now.
#[test]
#[ignore = "real computer: CI"]
fn other_start_is_gone() {
    let mut child = start("quiet");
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
    // Windows would open the same process for these two numbers.
    for near in [t.pid + 1, t.pid + 3] {
        assert_ne!(os.state(near, t.start_secs), ProcState::Alive);
    }
    assert!(child.runs());
}

/// AC-9.
#[test]
#[ignore = "real computer: CI"]
fn unopened_pid_is_refused() {
    let mut child = start("quiet");
    let t = target(&child);
    let os = Opened::default();
    for signal in [Signal::Term, Signal::Kill] {
        assert_eq!(os.kill(t.pid, signal), KillResult::NotOwned);
        assert_eq!(SysProcs.kill(t.pid, signal), KillResult::NotOwned);
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(child.runs());
}

/// AC-9: no program of Windows is ever `Alive` here, with its true start. This
/// test asks only: if it were wrong, ending one would stop the computer.
#[test]
#[ignore = "real computer: CI"]
fn system_processes_are_not_ours() {
    let names = "csrss.exe lsass.exe services.exe smss.exe svchost.exe wininit.exe winlogon.exe";
    let (mut asked, mut with_start) = (0, 0);
    for (pid, name) in processes() {
        if pid > 4 && !names.split(' ').any(|n| n.eq_ignore_ascii_case(&name)) {
            continue;
        }
        // SAFETY: takes no pointers; the result is checked.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) };
        // SAFETY: a new handle that nothing else owns.
        let handle = handle.map(|h| unsafe { OwnedHandle::from_raw_handle(h.0) });
        let start = handle.ok().and_then(|h| started(HANDLE(h.as_raw_handle())));
        with_start += usize::from(start.is_some());
        asked += 1;
        let pid = i32::try_from(pid).expect("a pid");
        // A svchost of the signed-in user is ours, and denied by its name.
        let state = SysProcs.state(pid, start.unwrap_or(0));
        if name.eq_ignore_ascii_case("svchost.exe") && state == ProcState::Alive {
            continue;
        }
        assert_ne!(state, ProcState::Alive, "{name}");
    }
    println!("system processes: {asked} asked, {with_start} with their start");
    assert!(asked > 5 && with_start > 0);
}

fn processes() -> Vec<(u32, String)> {
    // SAFETY: plain values; the result is a new handle that nothing else owns.
    let list = unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).expect("the processes");
        OwnedHandle::from_raw_handle(list.0)
    };
    let list = HANDLE(list.as_raw_handle());
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).expect("a small size"),
        ..Default::default()
    };
    let mut found = Vec::new();
    // SAFETY: the list is open, and the entry says its size.
    let mut more = unsafe { Process32FirstW(list, &mut entry) };
    while more.is_ok() {
        let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        found.push((entry.th32ProcessID, name));
        // SAFETY: as above.
        more = unsafe { Process32NextW(list, &mut entry) };
    }
    found
}

/// AC-10: a row with a window is asked, and ends itself.
#[test]
#[ignore = "real computer: CI"]
fn a_window_is_asked_to_close() {
    let mut child = start_with_window("closes");
    let mut other = start_with_window("closes");
    let (os, tracker, now) = (RealOs::default(), QuitTracker::default(), Instant::now());
    let asked = row(vec![target(&child)], true);
    let done = execute(&os, &tracker, Some(asked), &ctx(), false, now).expect("asked");
    assert_eq!(done.outcome, QuitOutcome::Sent);
    assert_eq!(exit_code(&mut child), 0, "it ended itself");
    let phase = view_with(&tracker, &SysProcs, now).get(KEY).copied();
    assert_eq!(phase, Some(QuitPhase::Done));
    assert!(other.runs(), "a window of another program");
}

/// AC-10: a program that stays gets the second question, and then ends.
#[test]
#[ignore = "real computer: CI"]
fn a_window_that_stays_is_ended_by_the_force_only() {
    let mut child = start_with_window("stays");
    let (os, tracker, now) = (RealOs::default(), QuitTracker::default(), Instant::now());
    let asked = row(vec![target(&child)], true);
    execute(&os, &tracker, Some(asked.clone()), &ctx(), false, now).expect("asked");
    std::thread::sleep(Duration::from_secs(1));
    assert!(child.runs());
    let at5 = now + FORCE_AFTER;
    let phase = view_with(&tracker, &SysProcs, at5).get(KEY).copied();
    assert_eq!(phase, Some(QuitPhase::StillRunning));
    // A request of its own: it opens the process again.
    let done = execute(&RealOs::default(), &tracker, Some(asked), &ctx(), true, at5);
    assert!(done.expect("ended").escalate.is_empty());
    assert_eq!(exit_code(&mut child), ENDED);
}

/// AC-10, like Steam: the one with the window is asked and closes, and the others
/// stay, so the row has not closed. The force leaves what is in another row.
#[test]
#[ignore = "real computer: CI"]
fn a_row_has_closed_when_all_of_it_is_gone() {
    let (mut helper, mut app) = (start_with_window("closes"), start("quiet"));
    let mut elsewhere = start("quiet");
    let (os, tracker, now) = (RealOs::default(), QuitTracker::default(), Instant::now());
    let (stays, moves) = (target(&app), target(&elsewhere));
    let listed = row(vec![target(&helper), stays, moves], false);
    execute(&os, &tracker, Some(listed), &ctx(), false, now).expect("asked");
    assert_eq!(exit_code(&mut helper), 0, "it ended itself");
    assert!(app.runs() && elsewhere.runs(), "nothing is ended");
    let at5 = now + FORCE_AFTER;
    let phase = |now| view_with(&tracker, &SysProcs, now).get(KEY).copied();
    assert_eq!(phase(at5), Some(QuitPhase::StillRunning));
    let mut rest = row(vec![stays], false);
    rest.whole.as_mut().expect("the row").left.push(moves);
    execute(&RealOs::default(), &tracker, Some(rest), &ctx(), true, at5).expect("ended");
    assert_eq!(exit_code(&mut app), ENDED);
    assert!(elsewhere.runs());
    assert_eq!(phase(at5), Some(QuitPhase::Forcing), "one still runs");
}

/// AC-10: an app with an open dialog refuses, and nothing is ended in its place.
#[test]
#[ignore = "real computer: CI"]
fn a_disabled_window_refuses() {
    let mut child = start_with_window("waits");
    let (os, tracker, now) = (RealOs::default(), QuitTracker::default(), Instant::now());
    for asks_app in [true, false] {
        let asked = row(vec![target(&child)], asks_app);
        let done = execute(&os, &tracker, Some(asked), &ctx(), false, now);
        assert_eq!(done, Err(QuitError::Failed));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(child.runs());
}

/// AC-10: no window, so the listed process ends, and only that one.
#[test]
#[ignore = "real computer: CI"]
fn a_listed_process_ends_at_once() {
    let (mut child, mut other) = (start("quiet"), start("quiet"));
    let (os, tracker, now) = (RealOs::default(), QuitTracker::default(), Instant::now());
    let listed = row(vec![target(&child)], false);
    execute(&os, &tracker, Some(listed), &ctx(), false, now).expect("ended");
    assert_eq!(exit_code(&mut child), ENDED);
    assert!(other.runs());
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

/// The numbers of a real desktop, without names.
#[test]
#[ignore = "real computer: CI"]
fn the_window_list_answers() {
    let before = Instant::now();
    let windows = top_windows::try_list().expect("a list");
    let took = before.elapsed();
    let programs: HashSet<i32> = windows.iter().map(|w| w.pid).collect();
    println!(
        "windows: {} of {} programs, listed in {took:?}",
        windows.len(),
        programs.len()
    );
    assert!(windows.iter().all(|w| w.pid > 4 && w.hwnd != 0));
}
