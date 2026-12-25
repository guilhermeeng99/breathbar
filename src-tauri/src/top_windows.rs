//! The windows of other programs on Windows: whose they are (SPEC-0031 §3.8)
//! and which of them can be asked to close (SPEC-0032 §3.6).

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetWindowThreadProcessId};
use windows::core::BOOL;

/// One window that can be asked to close.
#[allow(dead_code)] // SPEC-0032 lists them
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopWindow {
    pub hwnd: isize,
    pub pid: i32,
}

// SPEC-0032 fills this: `EnumWindows` with the rules of its §3.6.
#[allow(dead_code)]
pub fn list() -> Vec<TopWindow> {
    Vec::new()
}

/// The program inside the frame of a store app. `hwnd` is a window of the class
/// `ApplicationFrameWindow`, which belongs to a program of Windows itself: the
/// app is its first child window from another process. `None`: cannot say.
#[allow(dead_code)] // SPEC-0031 (the app in front) and SPEC-0032 (`list`) call it
pub fn store_app_pid(hwnd: HWND) -> Option<u32> {
    let mut search = Search {
        frame: window_pid(hwnd)?,
        found: None,
    };
    let param = LPARAM(&raw mut search as isize);
    // SAFETY: `first_other` gets `param` back only during this call, while
    // `search` is alive and not used here. The result says nothing: it is also
    // false when the callback stops the walk.
    let _ = unsafe { EnumChildWindows(Some(hwnd), Some(first_other), param) };
    search.found
}

struct Search {
    frame: u32,
    found: Option<u32>,
}

/// Stops at the first child window of another process.
unsafe extern "system" fn first_other(child: HWND, param: LPARAM) -> BOOL {
    // SAFETY: `param` is the `Search` that `store_app_pid` lends for the walk;
    // nothing else uses it meanwhile.
    let search = unsafe { &mut *(param.0 as *mut Search) };
    search.found = window_pid(child).filter(|&pid| pid != search.frame);
    BOOL::from(search.found.is_none())
}

/// `None` when the window is gone.
fn window_pid(hwnd: HWND) -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: `pid` is valid for the call; any handle value is allowed.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    (thread != 0 && pid != 0).then_some(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_gone_has_no_app() {
        assert_eq!(window_pid(HWND::default()), None);
        assert_eq!(store_app_pid(HWND::default()), None);
    }
}
