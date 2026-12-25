//! The app in front on Windows (SPEC-0031 §3.8). There is no observer: the fast
//! job asks with `poll` before it drains. The list itself is `front_tracker`.

use std::sync::Arc;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
};

use super::front_tracker::{Front, apply};
pub use super::front_tracker::{FrontSource, drain, known};
use crate::top_windows::store_app_pid;

/// The frame around store apps. It belongs to a program of Windows itself.
const STORE_FRAME: &str = "ApplicationFrameWindow";
/// The documented longest class name, and its NUL.
const CLASS_LEN: usize = 257;

/// Asks once which app is in front: a pid, nobody (the last answer stays), or
/// "cannot say". The calls read what Windows already holds: no window is asked.
pub fn poll(src: &Arc<FrontSource>) {
    apply(src, front());
}

pub(super) fn front() -> Front {
    // SAFETY: no argument; null means that no window is in front.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return Front::Nobody;
    }
    let mut pid = 0u32;
    // SAFETY: `pid` is a valid out-pointer; a window that is gone gives 0.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if thread == 0 || pid == 0 {
        return Front::Nobody;
    }
    let pid = if class_name(hwnd) == STORE_FRAME {
        store_app_pid(hwnd)
    } else {
        Some(pid)
    };
    pid.and_then(|pid| i32::try_from(pid).ok())
        .map_or(Front::CannotSay, Front::Pid)
}

/// Empty when the window is gone.
fn class_name(hwnd: HWND) -> String {
    let mut name = [0u16; CLASS_LEN];
    // SAFETY: the call gets the buffer with its length; any handle is allowed.
    let len = unsafe { GetClassNameW(hwnd, &mut name) };
    let len = usize::try_from(len).unwrap_or(0).min(name.len());
    String::from_utf16_lossy(&name[..len])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_gone_has_no_class() {
        assert_eq!(class_name(HWND::default()), "");
    }
}
