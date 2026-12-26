//! The app in front on Linux (SPEC-0031 §3.8). There is no observer: the fast
//! job asks with `poll` before it drains. The list itself is `front_tracker`.
//! Only an X11 desktop can answer, through the connection that GTK has anyway.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use gtk::glib::translate::{ToGlibPtr, from_glib_full};
use gtk::{gdk, glib};

use super::front_tracker::{Front, apply};
pub use super::front_tracker::{FrontSource, drain, known};
use super::rules_linux::{is_wayland, owner, window_pid};

/// What the GTK thread found, until the next poll takes it.
static ANSWER: Mutex<Option<Front>> = Mutex::new(None);
/// One question at a time: a busy GTK thread gets no queue of them.
static ASKED: AtomicBool = AtomicBool::new(false);

/// Takes the answer to the poll before, and asks again: GTK answers only on its
/// own thread, and the sampler never waits for that one.
pub fn poll(src: &Arc<FrontSource>) {
    if !can_ask() {
        return apply(src, Front::CannotSay);
    }
    let answer = ANSWER.lock().unwrap_or_else(|p| p.into_inner()).take();
    match answer {
        // A sandbox tells its own pid, which means another program here.
        Some(Front::Pid(pid)) if !is_ours(pid) => apply(src, Front::CannotSay),
        Some(front) => apply(src, front),
        None => {}
    }
    if !ASKED.swap(true, Ordering::AcqRel) {
        glib::idle_add_once(|| {
            let front = front();
            *ANSWER.lock().unwrap_or_else(|p| p.into_inner()) = Some(front);
            ASKED.store(false, Ordering::Release);
        });
    }
}

/// Decided once, from the session and not from GDK: Breathbar itself runs
/// through XWayland, which shows only some of the windows.
fn can_ask() -> bool {
    static CAN_ASK: OnceLock<bool> = OnceLock::new();
    *CAN_ASK.get_or_init(|| {
        let var = |name| std::env::var(name).ok();
        let wayland = is_wayland(
            var("XDG_SESSION_TYPE").as_deref(),
            var("WAYLAND_DISPLAY").as_deref(),
        );
        let x11 = !wayland && var("DISPLAY").is_some_and(|d| !d.is_empty());
        log::info!(
            "sampler: the app in front is {} (wayland={wayland})",
            if x11 {
                "read from X11"
            } else {
                "not known here"
            }
        );
        x11
    })
}

/// Runs on the GTK thread. A window can go away at any moment: the error trap
/// keeps GDK from ending the program for it.
pub(super) fn front() -> Front {
    if !gtk::is_initialized_main_thread() {
        return Front::CannotSay;
    }
    gdk::error_trap_push();
    let front = active_window_pid();
    gdk::error_trap_pop_ignored();
    front
}

fn active_window_pid() -> Front {
    let Some(screen) = gdk::Screen::default() else {
        return Front::CannotSay;
    };
    // SAFETY: a live screen, on the GTK thread. The answer is null or a
    // reference that is ours, which `from_glib_full` takes over.
    let window: Option<gdk::Window> = unsafe {
        from_glib_full(gdk::ffi::gdk_screen_get_active_window(
            screen.to_glib_none().0,
        ))
    };
    let Some(window) = window else {
        return Front::Nobody;
    };
    let property = gdk::Atom::intern("_NET_WM_PID");
    let cardinal = gdk::Atom::intern("CARDINAL");
    // 4: one value. X11 counts in 4 bytes, and GDK gives back a C `long`.
    gdk::property_get(&window, &property, &cardinal, 0, 4, 0)
        .and_then(|(_, format, data)| window_pid(format, &data))
        .map_or(Front::CannotSay, Front::Pid)
}

/// Whether `pid` is a process of this user, as seen from here.
fn is_ours(pid: i32) -> bool {
    // SAFETY: no argument and no failure.
    let me = unsafe { libc::getuid() };
    fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|status| owner(&status))
        == Some(me)
}

#[cfg(test)]
#[path = "frontmost_linux_tests.rs"]
pub(super) mod tests;
