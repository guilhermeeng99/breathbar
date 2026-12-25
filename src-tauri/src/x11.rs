//! The windows of other programs on Linux that can be asked to close
//! (SPEC-0032 §3.6), through a connection of its own to the X server.
//!
//! Xlib is not told to expect threads (`XInitThreads` must be its first call,
//! and GTK makes that). So `init` opens the connection on the main thread, where
//! Xlib sets up what connections share, and the mutex lets in one thread at a time.

use std::ffi::{CStr, c_int, c_long, c_uchar, c_ulong};
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};

use gtk::gdk;
use gtk::gdk::prelude::DisplayExtManual;
use x11_dl::xlib::{self, Display, XErrorEvent, Xlib};

use crate::close_rules::{X11Facts, x11_pid};

/// One window with a known program that accepts a request to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct X11Window {
    pub id: u64,
    pub pid: i32,
}

/// `None`: GTK does not run on X11, so no window is ever listed. This code must
/// not be what starts XWayland.
static CONNECTION: Mutex<Option<Connection>> = Mutex::new(None);

/// Call it once at start, on the main thread, after GTK started.
pub fn init() {
    if !gdk::Display::default().is_some_and(|d| d.backend().is_x11()) {
        log::info!("x11: not an X11 display, no window can be asked to close");
        return;
    }
    let connection = Connection::open();
    if connection.is_none() {
        log::warn!("x11: no connection, no window can be asked to close");
    }
    *lock() = connection;
}

/// The windows of every program, for the process list. Empty when the X server
/// does not tell.
#[allow(dead_code)] // the sampler of SPEC-0032 §3.2 calls it
pub fn list() -> Vec<X11Window> {
    lock()
        .as_ref()
        .and_then(Connection::windows)
        .unwrap_or_default()
}

/// Asks each window of `pids` to close, as a window list does for the person,
/// and waits for no program. `(pid, sent)` per window. `None`: the windows could
/// not be read, which is not the same as no window.
pub fn ask_to_close(pids: &[i32]) -> Option<Vec<(i32, bool)>> {
    match lock().as_ref() {
        Some(connection) => connection.ask_to_close(pids),
        None => Some(Vec::new()),
    }
}

fn lock() -> MutexGuard<'static, Option<Connection>> {
    CONNECTION.lock().unwrap_or_else(|p| p.into_inner())
}

type Handler = unsafe extern "C" fn(*mut Display, *mut XErrorEvent) -> c_int;

/// The display of our connection, for `on_error`.
static OURS: AtomicPtr<Display> = AtomicPtr::new(ptr::null_mut());
/// Who handled errors before us: GTK.
static BEFORE: OnceLock<Option<Handler>> = OnceLock::new();

/// A window can vanish between two questions about it, and Xlib's own handler
/// ends the program for that. The question itself also fails, which is enough.
unsafe extern "C" fn on_error(display: *mut Display, event: *mut XErrorEvent) -> c_int {
    if display == OURS.load(Ordering::Acquire) {
        return 0;
    }
    match BEFORE.get() {
        // SAFETY: the handler that Xlib had, with the values that Xlib gave us.
        Some(Some(before)) => unsafe { before(display, event) },
        _ => 0,
    }
}

/// Property values in the two sizes that are read here. Xlib gives 32-bit values
/// as `long`, which has 64 bits.
trait Item: Copy {
    const FORMAT: c_int;
}
impl Item for u8 {
    const FORMAT: c_int = 8;
}
impl Item for c_ulong {
    const FORMAT: c_int = 32;
}

/// The question failed: the window is gone, or the answer is absurdly long.
struct Failed;

pub struct Connection {
    xlib: Xlib,
    display: *mut Display,
    root: xlib::Window,
    client_list: xlib::Atom,
    close_window: xlib::Atom,
    window_pid: xlib::Atom,
    machine: xlib::Atom,
    protocols: xlib::Atom,
    delete: xlib::Atom,
}

// SAFETY: a connection is not tied to a thread. Two threads must not use it at
// the same time, and the mutex around the only one sees to that.
unsafe impl Send for Connection {}

impl Connection {
    /// `None`: there is no Xlib or no X server.
    pub fn open() -> Option<Self> {
        let xlib = Xlib::open().ok()?;
        // SAFETY: a null name means `$DISPLAY`; the result is checked.
        let display = unsafe { (xlib.XOpenDisplay)(ptr::null()) };
        if display.is_null() {
            return None;
        }
        OURS.store(display, Ordering::Release);
        // SAFETY: the handler has the right type and lives as long as the program.
        BEFORE.get_or_init(|| unsafe { (xlib.XSetErrorHandler)(Some(on_error)) });
        // SAFETY: the display is open, and the name is a C string.
        let atom = |name: &CStr| unsafe { (xlib.XInternAtom)(display, name.as_ptr(), xlib::False) };
        Some(Self {
            // SAFETY: the display is open.
            root: unsafe { (xlib.XDefaultRootWindow)(display) },
            client_list: atom(c"_NET_CLIENT_LIST"),
            close_window: atom(c"_NET_CLOSE_WINDOW"),
            window_pid: atom(c"_NET_WM_PID"),
            machine: atom(c"WM_CLIENT_MACHINE"),
            protocols: atom(c"WM_PROTOCOLS"),
            delete: atom(c"WM_DELETE_WINDOW"),
            display,
            xlib,
        })
    }

    /// The windows that the window manager knows and that can be asked. `None`:
    /// could not be read. No list at all is no window: nobody manages them.
    pub fn windows(&self) -> Option<Vec<X11Window>> {
        let clients = self.property::<c_ulong>(self.root, self.client_list, xlib::XA_WINDOW, 8192);
        let this_machine = std::fs::read("/proc/sys/kernel/hostname").unwrap_or_default();
        let windows = clients.ok()?.unwrap_or_default().into_iter();
        let found = windows
            .filter_map(|id| {
                let pid = self.pid_of(id, &this_machine)?;
                Some(X11Window { id, pid })
            })
            .collect();
        self.settle();
        Some(found)
    }

    fn pid_of(&self, window: xlib::Window, this_machine: &[u8]) -> Option<i32> {
        let pid = self.property::<c_ulong>(window, self.window_pid, xlib::XA_CARDINAL, 1);
        let machine = self.property::<u8>(window, self.machine, xlib::XA_STRING, 256);
        let protocols = self.property::<c_ulong>(window, self.protocols, xlib::XA_ATOM, 256);
        let facts = X11Facts {
            pid: &pid.ok()??,
            machine: &machine.ok()??,
            protocols: &protocols.ok()??,
        };
        x11_pid(&facts, this_machine, self.delete)
    }

    pub fn ask_to_close(&self, pids: &[i32]) -> Option<Vec<(i32, bool)>> {
        let windows = self.windows()?;
        let theirs = windows.iter().filter(|w| pids.contains(&w.pid));
        let asked = theirs.map(|w| (w.pid, self.send_close(w.id))).collect();
        self.settle();
        Some(asked)
    }

    /// `_NET_CLOSE_WINDOW` to the root, where the window manager reads it. It
    /// then asks the window with `WM_DELETE_WINDOW`.
    fn send_close(&self, window: xlib::Window) -> bool {
        let mut data = xlib::ClientMessageData::new();
        // [0]: the time of the click, unknown. [1]: 2 = the person wants it.
        data.set_long(1, 2);
        let mut event = xlib::XEvent {
            client_message: xlib::XClientMessageEvent {
                type_: xlib::ClientMessage,
                serial: 0,
                send_event: xlib::True,
                display: self.display,
                window,
                message_type: self.close_window,
                format: 32,
                data,
            },
        };
        let mask = xlib::SubstructureNotifyMask | xlib::SubstructureRedirectMask;
        // SAFETY: the display is open, and the event is valid for the call.
        let sent = unsafe {
            (self.xlib.XSendEvent)(self.display, self.root, xlib::False, mask, &mut event)
        };
        sent != 0
    }

    /// `Ok(None)`: the window has no such property, or one of another type.
    /// `limit`: units of 32 bits.
    fn property<T: Item>(
        &self,
        window: xlib::Window,
        name: xlib::Atom,
        kind: xlib::Atom,
        limit: c_long,
    ) -> Result<Option<Vec<T>>, Failed> {
        let (mut found, mut format): (xlib::Atom, c_int) = (0, 0);
        let (mut count, mut left): (c_ulong, c_ulong) = (0, 0);
        let mut data: *mut c_uchar = ptr::null_mut();
        // SAFETY: the display is open, and the five results are valid for the call.
        let status = unsafe {
            (self.xlib.XGetWindowProperty)(
                self.display,
                window,
                name,
                0,
                limit,
                xlib::False,
                kind,
                &mut found,
                &mut format,
                &mut count,
                &mut left,
                &mut data,
            )
        };
        let result = if status != c_int::from(xlib::Success) {
            Err(Failed)
        } else if found != kind || format != T::FORMAT || data.is_null() {
            Ok(None)
        } else if left > 0 {
            Err(Failed)
        } else {
            let len = usize::try_from(count).unwrap_or(0);
            // SAFETY: Xlib allocated `count` items of this format, as `long` for 32.
            Ok(Some(
                unsafe { std::slice::from_raw_parts(data.cast::<T>(), len) }.to_vec(),
            ))
        };
        if !data.is_null() {
            // SAFETY: Xlib allocated it, and it was copied above.
            unsafe { (self.xlib.XFree)(data.cast()) };
        }
        result
    }

    /// Sends what waits, takes the errors, and drops the events that every
    /// program gets, such as a new keyboard layout: nobody here reads them.
    fn settle(&self) {
        // SAFETY: the display is open.
        unsafe { (self.xlib.XSync)(self.display, xlib::True) };
    }
}

#[cfg(test)]
#[path = "x11_live_ci.rs"]
mod live_ci;
