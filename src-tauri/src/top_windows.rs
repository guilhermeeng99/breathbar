//! The windows of other programs on Windows: whose they are (SPEC-0031 §3.8)
//! and which of them can be asked to close (SPEC-0032 §3.6).

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetWindow,
    GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

use crate::close_rules::{Holder, WindowFacts, holder};

/// One window that can be asked to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopWindow {
    pub hwnd: isize,
    pub pid: i32,
}

/// The windows of every program, for the process list. Empty when Windows does
/// not tell.
#[allow(dead_code)] // the sampler of SPEC-0032 §3.2 calls it
pub fn list() -> Vec<TopWindow> {
    try_list().unwrap_or_default()
}

/// `None`: Windows did not list them, which is not the same as no window. A quit
/// must not end a process because of it.
pub fn try_list() -> Option<Vec<TopWindow>> {
    let mut found: Vec<TopWindow> = Vec::new();
    let param = LPARAM(&raw mut found as isize);
    // SAFETY: `add_window` gets `param` back only during this call, while
    // `found` is alive and not used here.
    match unsafe { EnumWindows(Some(add_window), param) } {
        Ok(()) => Some(found),
        Err(e) => {
            log::warn!("windows: no list: {e}");
            None
        }
    }
}

/// Goes on to the next window in any case.
unsafe extern "system" fn add_window(hwnd: HWND, param: LPARAM) -> BOOL {
    // SAFETY: `param` is the list that `try_list` lends for the walk; nothing
    // else uses it meanwhile.
    let found = unsafe { &mut *(param.0 as *mut Vec<TopWindow>) };
    if let Some(pid) = holder_pid(hwnd) {
        found.push(TopWindow {
            hwnd: hwnd.0 as isize,
            pid,
        });
    }
    BOOL::from(true)
}

/// The program that this window can be asked to close for.
fn holder_pid(hwnd: HWND) -> Option<i32> {
    let mut class = [0u16; 64];
    // SAFETY: the buffer is valid for the call, which cuts a longer name.
    let len = unsafe { GetClassNameW(hwnd, &mut class) };
    let class = String::from_utf16_lossy(&class[..usize::try_from(len).unwrap_or(0)]);
    // SAFETY: plain questions about a handle. For a window that is gone they
    // answer zero or an error, and none of them waits for its program.
    let (visible, owner, style) = unsafe {
        (
            IsWindowVisible(hwnd).as_bool(),
            GetWindow(hwnd, GW_OWNER),
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE),
        )
    };
    let has = |bit: u32| style & bit as isize != 0;
    let facts = WindowFacts {
        visible,
        owned: owner.is_ok(),
        tool: has(WS_EX_TOOLWINDOW.0),
        app: has(WS_EX_APPWINDOW.0),
        class: &class,
    };
    let pid = match holder(&facts) {
        Holder::Maker => window_pid(hwnd),
        Holder::AppInside => store_app_pid(hwnd),
        Holder::Nobody => None,
    }?;
    i32::try_from(pid).ok()
}

/// Asks the window to close, like its X button, and waits for no answer. False
/// when it was not asked: it waits for its own dialog, it is not the listed one
/// any more, or it belongs to a program with more rights.
pub fn ask_to_close(window: &TopWindow) -> bool {
    let hwnd = HWND(window.hwnd as *mut _);
    // Windows gives the handle of a closed window to a new one.
    if holder_pid(hwnd) != Some(window.pid) {
        return false;
    }
    // SAFETY: a plain question about a handle, as above.
    if !unsafe { IsWindowEnabled(hwnd) }.as_bool() {
        return false;
    }
    // SAFETY: `WM_CLOSE` carries no pointer, and the call only queues it.
    unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// The program inside the frame of a store app. `hwnd` is a window of the class
/// `ApplicationFrameWindow`, which belongs to a program of Windows itself: the
/// app is its first child window from another process. `None`: cannot say.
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
