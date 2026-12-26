//! The graphical session on Linux (SPEC-0033 §3.7). GTK 3 on Wayland cannot
//! move a window, keep it on top or hide it from the task list; through
//! XWayland it can.

use std::ffi::OsStr;

/// X11 first; native Wayland where there is no XWayland.
#[cfg(target_os = "linux")]
const X11_FIRST: &str = "x11,wayland";

/// The first statement of `run()`: GTK reads `GDK_BACKEND` when it starts. The
/// programs that Breathbar opens must not inherit it (SPEC-0034).
#[cfg(target_os = "linux")]
pub fn prefer_x11() {
    let var = |name: &str| std::env::var_os(name);
    if wants_x11(
        var("GDK_BACKEND").as_deref(),
        var("WAYLAND_DISPLAY").as_deref(),
        var("XDG_SESSION_TYPE").as_deref(),
    ) {
        // SAFETY: `run()` calls this before anything else and `main` only calls
        // `run()`, so no other thread exists that could read the environment.
        unsafe { std::env::set_var("GDK_BACKEND", X11_FIRST) };
    }
}

/// PURE. `backend` is `GDK_BACKEND`, `wayland` `WAYLAND_DISPLAY`, `session`
/// `XDG_SESSION_TYPE`. A backend that the user chose wins.
pub fn wants_x11(
    backend: Option<&OsStr>,
    wayland: Option<&OsStr>,
    session: Option<&OsStr>,
) -> bool {
    backend.is_none()
        && (wayland.is_some_and(|name| !name.is_empty())
            || session.is_some_and(|kind| kind == "wayland"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x11_first() {
        for (backend, wayland, session, wanted) in [
            (None, Some("wayland-0"), Some("wayland"), true),
            (None, Some("wayland-0"), None, true),
            (None, None, Some("wayland"), true),
            (None, Some(""), Some("wayland"), true),
            (None, Some(""), Some("x11"), false),
            (None, Some(""), None, false),
            (None, None, Some("x11"), false),
            (None, None, Some("tty"), false),
            (None, None, None, false),
            (Some("wayland"), Some("wayland-0"), Some("wayland"), false),
            (Some("x11"), Some("wayland-0"), Some("wayland"), false),
            (Some(""), Some("wayland-0"), Some("wayland"), false),
        ] {
            let got = wants_x11(
                backend.map(OsStr::new),
                wayland.map(OsStr::new),
                session.map(OsStr::new),
            );
            assert_eq!(got, wanted, "{backend:?} {wayland:?} {session:?}");
        }
    }
}
