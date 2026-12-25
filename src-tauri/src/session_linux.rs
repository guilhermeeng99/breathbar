//! The graphical session on Linux (SPEC-0033 §3.7). GTK 3 on Wayland cannot
//! move a window, keep it on top or hide it from the task list; through
//! XWayland it can.

use std::ffi::OsStr;

/// The first statement of `run()`: GTK reads `GDK_BACKEND` when it starts.
// SPEC-0033 fills this: sets `x11,wayland` when `wants_x11` says so.
#[cfg(target_os = "linux")]
pub fn prefer_x11() {}

/// PURE. `backend` is `GDK_BACKEND`, `wayland` `WAYLAND_DISPLAY`, `session`
/// `XDG_SESSION_TYPE`.
// SPEC-0033 fills this.
#[allow(dead_code)]
pub fn wants_x11(
    _backend: Option<&OsStr>,
    _wayland: Option<&OsStr>,
    _session: Option<&OsStr>,
) -> bool {
    false
}
