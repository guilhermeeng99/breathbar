//! SPEC-0031 §3.8 on X11. The CI computers have an X server without a window
//! manager, so a test plays that part: it needs a process of its own, because GTK
//! starts once and belongs to one thread.

use std::ffi::CString;
use std::process::Command;
use std::ptr::null_mut;

use x11_dl::xlib::{Display, PropModeReplace, XA_ATOM, XA_CARDINAL, XA_WINDOW, Xlib};

use super::*;

/// Runs `x11_child` with an X11 session around it. Called by `live_ci`.
pub fn run_x11_child() {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "--ignored", "--nocapture"])
        .arg("sampler::frontmost::tests::x11_child")
        .env("XDG_SESSION_TYPE", "x11")
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "the child test ran: {stdout}");
}

struct FakeManager {
    x: Xlib,
    display: *mut Display,
    root: u64,
}

impl FakeManager {
    /// Says "a window manager is here, and it tells which window is active".
    fn start() -> Self {
        let x = Xlib::open().unwrap();
        // SAFETY: null means the server of `DISPLAY`; the result is checked.
        let display = unsafe { (x.XOpenDisplay)(null_mut()) };
        assert!(!display.is_null(), "no X server: run under xvfb-run");
        // SAFETY: an open connection.
        let root = unsafe { (x.XDefaultRootWindow)(display) };
        let me = Self { x, display, root };
        let check = me.window();
        let supported = me.atom("_NET_ACTIVE_WINDOW");
        me.set(me.root, "_NET_SUPPORTED", XA_ATOM, supported);
        me.set(me.root, "_NET_SUPPORTING_WM_CHECK", XA_WINDOW, check);
        me.set(check, "_NET_SUPPORTING_WM_CHECK", XA_WINDOW, check);
        me
    }

    fn atom(&self, name: &str) -> u64 {
        let name = CString::new(name).unwrap();
        // SAFETY: an open connection and a NUL-terminated name.
        unsafe { (self.x.XInternAtom)(self.display, name.as_ptr(), 0) }
    }

    fn window(&self) -> u64 {
        // SAFETY: an open connection and its root window.
        unsafe { (self.x.XCreateSimpleWindow)(self.display, self.root, 0, 0, 9, 9, 0, 0, 0) }
    }

    /// One value of format 32: Xlib reads a C `long`.
    fn set(&self, window: u64, property: &str, kind: u64, value: u64) {
        let property = self.atom(property);
        let data = (&raw const value).cast();
        // SAFETY: an open connection and one value that lives through the call.
        unsafe {
            (self.x.XChangeProperty)(
                self.display,
                window,
                property,
                kind,
                32,
                PropModeReplace,
                data,
                1,
            );
            (self.x.XSync)(self.display, 0);
        }
    }

    fn activate(&self, window: u64) {
        self.set(self.root, "_NET_ACTIVE_WINDOW", XA_WINDOW, window);
    }
}

#[test]
#[ignore = "child of live_x11_app_in_front (needs an X server)"]
fn x11_child() {
    let me = i32::try_from(std::process::id()).unwrap();
    assert_eq!(front(), Front::CannotSay, "GTK has not started");
    let x = FakeManager::start();
    gtk::init().unwrap();

    let app = x.window();
    x.set(app, "_NET_WM_PID", XA_CARDINAL, u64::from(me as u32));
    x.activate(app);
    assert_eq!(front(), Front::Pid(me));

    // The whole way: ask, let GTK answer, take the answer.
    let src = Arc::new(FrontSource::default());
    let tick = || {
        poll(&src);
        while glib::MainContext::default().iteration(false) {}
        poll(&src);
        (known(&src), drain(&src))
    };
    assert_eq!(tick(), (true, vec![me]));
    x.activate(0);
    assert_eq!(front(), Front::Nobody);

    // A window without a pid, then one whose pid is a program of someone else
    // (process 1; a sandbox tells a pid that means nothing here).
    let silent = x.window();
    x.activate(silent);
    assert_eq!(front(), Front::CannotSay);
    x.set(silent, "_NET_WM_PID", XA_CARDINAL, 1);
    assert_eq!(front(), Front::Pid(1));
    // SAFETY: no argument and no failure.
    if unsafe { libc::getuid() } != 0 {
        assert!(!tick().0, "not ours");
    }

    // A window that went away: no error from the X server ends the program.
    // SAFETY: an open connection and a window made above.
    unsafe {
        (x.x.XDestroyWindow)(x.display, silent);
        (x.x.XSync)(x.display, 0);
    }
    assert!(!matches!(front(), Front::Pid(_)), "{:?}", front());
    println!("live_ci x11: pid, nobody, no pid, foreign pid, gone: ok");
}

#[test]
fn only_a_process_of_this_user_is_ours() {
    assert!(is_ours(i32::try_from(std::process::id()).unwrap()));
    assert!(!is_ours(i32::MAX), "no such process");
}
