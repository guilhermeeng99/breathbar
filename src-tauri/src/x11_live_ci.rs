//! SPEC-0032 §3.6 on a real X server. The test plays the window manager: it sets
//! the list of windows and reads what is sent to the root.

use std::ffi::{CStr, c_int, c_uchar, c_ulong};
use std::ptr;

use x11_dl::xlib::{self, Display, Xlib};

use super::*;
use crate::test_child::{self, wait_for};

const CHILD: &str = "x11::live_ci::init_child";

/// Another program on the same display.
struct Desktop {
    xlib: Xlib,
    display: *mut Display,
    root: xlib::Window,
}

impl Desktop {
    fn open() -> Self {
        let xlib = Xlib::open().expect("libX11");
        // SAFETY: a null name means `$DISPLAY`; the result is checked.
        let display = unsafe { (xlib.XOpenDisplay)(ptr::null()) };
        assert!(!display.is_null(), "an X server");
        // SAFETY: the display is open.
        let root = unsafe { (xlib.XDefaultRootWindow)(display) };
        let mask = xlib::SubstructureRedirectMask | xlib::SubstructureNotifyMask;
        // SAFETY: as above. Only one program may do this: there is no window manager.
        unsafe { (xlib.XSelectInput)(display, root, mask) };
        Self {
            xlib,
            display,
            root,
        }
    }

    fn atom(&self, name: &CStr) -> xlib::Atom {
        // SAFETY: the display is open, and the name is a C string.
        unsafe { (self.xlib.XInternAtom)(self.display, name.as_ptr(), xlib::False) }
    }

    fn window(&self) -> xlib::Window {
        // SAFETY: the display is open; plain numbers.
        unsafe { (self.xlib.XCreateSimpleWindow)(self.display, self.root, 0, 0, 50, 50, 0, 0, 0) }
    }

    fn set(&self, window: xlib::Window, name: &CStr, kind: xlib::Atom, values: &[c_ulong]) {
        let count = c_int::try_from(values.len()).expect("a short list");
        self.change(window, name, kind, 32, values.as_ptr().cast(), count);
    }

    fn set_text(&self, window: xlib::Window, name: &CStr, text: &[u8]) {
        let count = c_int::try_from(text.len()).expect("a short text");
        self.change(window, name, xlib::XA_STRING, 8, text.as_ptr(), count);
    }

    fn change(
        &self,
        window: xlib::Window,
        name: &CStr,
        kind: xlib::Atom,
        format: c_int,
        data: *const c_uchar,
        count: c_int,
    ) {
        let (name, replace) = (self.atom(name), xlib::PropModeReplace);
        // SAFETY: the display is open, and `data` has `count` items of the format.
        unsafe {
            (self.xlib.XChangeProperty)(
                self.display,
                window,
                name,
                kind,
                format,
                replace,
                data,
                count,
            )
        };
    }

    /// A window as GTK or Qt makes it.
    fn app(&self, pid: u32, machine: &[u8]) -> xlib::Window {
        let window = self.window();
        self.set(window, c"_NET_WM_PID", xlib::XA_CARDINAL, &[pid.into()]);
        self.set_text(window, c"WM_CLIENT_MACHINE", machine);
        let delete = [self.atom(c"WM_TAKE_FOCUS"), self.atom(c"WM_DELETE_WINDOW")];
        self.set(window, c"WM_PROTOCOLS", xlib::XA_ATOM, &delete);
        window
    }

    fn list(&self, windows: &[xlib::Window]) {
        self.set(self.root, c"_NET_CLIENT_LIST", xlib::XA_WINDOW, windows);
        self.sync();
    }

    fn sync(&self) {
        // SAFETY: the display is open.
        unsafe { (self.xlib.XSync)(self.display, xlib::False) };
    }

    /// The next message that a window manager would get.
    fn message(&self) -> Option<xlib::XClientMessageEvent> {
        let mut event = xlib::XEvent { pad: [0; 24] };
        // SAFETY: the display is open, and the event is valid for the call. After
        // `True` it is a client message.
        unsafe {
            let found = (self.xlib.XCheckTypedEvent)(self.display, xlib::ClientMessage, &mut event);
            (found == xlib::True).then_some(event.client_message)
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let list = self.atom(c"_NET_CLIENT_LIST");
        // SAFETY: the display is open, and nothing uses it after this. The server
        // removes the windows of this connection.
        unsafe {
            (self.xlib.XDeleteProperty)(self.display, self.root, list);
            (self.xlib.XCloseDisplay)(self.display);
        }
    }
}

/// An id that no program ever gets from the server here.
const NO_WINDOW: xlib::Window = 0x0123_4567;

fn host_name() -> Vec<u8> {
    let name = std::fs::read("/proc/sys/kernel/hostname").expect("the name of this computer");
    name.trim_ascii_end().to_vec()
}

#[test]
#[ignore = "real computer: CI"]
fn windows_are_listed_and_asked() {
    let ours = Connection::open().expect("a connection");
    assert_eq!(ours.windows(), Some(vec![]), "no window manager, no list");
    let desktop = Desktop::open();
    let here = host_name();
    let (pid, other) = (std::process::id(), 4_000_000);
    let app = desktop.app(pid, &here);
    let elsewhere = desktop.app(pid, b"another-computer");
    let deaf = desktop.window();
    desktop.set(deaf, c"_NET_WM_PID", xlib::XA_CARDINAL, &[pid.into()]);
    desktop.set_text(deaf, c"WM_CLIENT_MACHINE", &here);
    let second = desktop.app(other, &here);
    // The window that is gone makes the server answer with an error, which
    // Xlib's own handler takes as the end of the program.
    desktop.list(&[NO_WINDOW, app, elsewhere, deaf, second]);

    let ids = |windows: Option<Vec<X11Window>>| -> Vec<(u64, i32)> {
        let windows = windows.expect("a list").into_iter();
        windows.map(|w| (w.id, w.pid)).collect()
    };
    let (pid, other) = (pid.cast_signed(), other.cast_signed());
    assert_eq!(ids(ours.windows()), [(app, pid), (second, other)]);

    assert_eq!(ours.ask_to_close(&[pid]), Some(vec![(pid, true)]));
    let message = wait_for("message", || desktop.message());
    assert_eq!(message.window, app);
    assert_eq!(message.message_type, desktop.atom(c"_NET_CLOSE_WINDOW"));
    assert_eq!(message.format, 32);
    assert_eq!(message.data.as_longs(), [0, 2, 0, 0, 0]);
    assert!(desktop.message().is_none(), "one window, one message");
    assert_eq!(ours.ask_to_close(&[1, 7]), Some(vec![]));
    desktop.sync();
    assert!(desktop.message().is_none());

    // It vanishes between the list and the questions.
    // SAFETY: the display is open; a window of this connection.
    unsafe { (desktop.xlib.XDestroyWindow)(desktop.display, app) };
    desktop.sync();
    assert_eq!(ids(ours.windows()), [(second, other)]);
    assert_eq!(ours.ask_to_close(&[pid]), Some(vec![]));
}

/// No test of its own: the next one starts it.
#[test]
#[ignore = "real computer: CI"]
fn init_child() {
    if test_child::mode().is_none() {
        return;
    }
    assert_eq!(ask_to_close(&[2]), Some(vec![]), "before the start");
    gtk::init().expect("a display");
    init();
    assert!(lock().is_some(), "GTK runs on X11 here");
    // From another thread, as the sampler does; one window of the list is gone.
    let listed = std::thread::spawn(list).join().expect("a list");
    assert_eq!(listed.len(), 1);
    // And GTK still works after our errors.
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    gtk::prelude::WidgetExt::realize(&window);
    assert_eq!(list().len(), 1);
}

#[test]
#[ignore = "real computer: CI"]
fn works_next_to_gtk() {
    let desktop = Desktop::open();
    let app = desktop.app(std::process::id(), &host_name());
    desktop.list(&[NO_WINDOW, app]);
    let mut child = test_child::command(CHILD, "init");
    let done = child.env("GDK_BACKEND", "x11").output().expect("a child");
    println!("{}", String::from_utf8_lossy(&done.stdout));
    eprintln!("{}", String::from_utf8_lossy(&done.stderr));
    assert!(done.status.success());
}
