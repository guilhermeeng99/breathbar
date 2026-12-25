//! The app in front on Windows (SPEC-0031 §3.8). There is no observer: the fast
//! job asks with `poll` before it drains. The list itself is `front_tracker`.

use std::sync::{Arc, Once};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
};
use windows::core::PWSTR;

use super::front_tracker::{Front, apply};
pub use super::front_tracker::{FrontSource, drain, known};
use super::rules_windows::front_in_session;
use super::sysctl::{CollectError, os};
use crate::top_windows::store_app_pid;

/// The frame around store apps. It belongs to a program of Windows itself.
const STORE_FRAME: &str = "ApplicationFrameWindow";
/// The documented longest class name, and its NUL.
const CLASS_LEN: usize = 257;

/// Asks once which app is in front: a pid, nobody (the last answer stays), or
/// "cannot say". The calls read what Windows already holds: no window is asked.
pub fn poll(src: &Arc<FrontSource>) {
    static FAILED: Once = Once::new();
    // In this order: when the lock comes between the two, the window does not count.
    let front = front();
    let flags = session_flags();
    if !matches!(flags, Ok(0 | 1)) {
        FAILED.call_once(|| log::warn!("sampler: app in front not known, session {flags:?}"));
    }
    apply(src, front_in_session(front, flags.ok()));
}

/// Whether the session of this program is locked: `SessionFlags`. The answer also
/// holds the user's name, which is never used.
pub(super) fn session_flags() -> Result<i32, CollectError> {
    const CALL: &str = "WTSQuerySessionInformationW";
    let mut buffer = PWSTR::null();
    let mut len = 0u32;
    // SAFETY: both out-pointers are valid for the call; no server means this PC.
    unsafe {
        WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buffer,
            &mut len,
        )
    }
    .map_err(|e| os(CALL, &e))?;
    let info = buffer.as_ptr().cast::<WTSINFOEXW>();
    let whole = !info.is_null() && len as usize >= size_of::<WTSINFOEXW>();
    // SAFETY: the buffer is as long as the struct, which is plain numbers.
    let info = whole.then(|| unsafe { info.read_unaligned() });
    let flags = info.filter(|info| info.Level == 1).map(|info| {
        // SAFETY: level 1 says that the union holds this one.
        unsafe { info.Data.WTSInfoExLevel1.SessionFlags }
    });
    // SAFETY: Windows made this buffer for us, and nothing points into it now.
    unsafe { WTSFreeMemory(buffer.as_ptr().cast()) };
    flags.ok_or(CollectError::Parse { what: CALL })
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
    fn our_flag_is_that_of_windows() {
        use crate::sampler::rules_windows::SESSION_UNLOCKED;
        use windows::Win32::System::RemoteDesktop::WTS_SESSIONSTATE_UNLOCK;
        assert_eq!(SESSION_UNLOCKED as u32, WTS_SESSIONSTATE_UNLOCK);
    }

    #[test]
    fn a_window_that_is_gone_has_no_class() {
        assert_eq!(class_name(HWND::default()), "");
    }
}
