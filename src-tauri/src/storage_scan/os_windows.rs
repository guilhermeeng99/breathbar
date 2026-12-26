//! The scan thread on Windows (SPEC-0034 §3.7).

use std::time::Duration;

use windows::Wdk::Storage::FileSystem::{
    RtlQueryThreadPlaceholderCompatibilityMode, RtlSetThreadPlaceholderCompatibilityMode,
};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetThreadTimes, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
};
use windows_registry::CURRENT_USER;

use crate::privacy::nofollow;
use crate::sampler::system::awake_time;

/// `PHCM_EXPOSE_PLACEHOLDERS` of `ntifs.h`: cloud files show what they are. It
/// is not in the metadata that the `windows` crate is made from.
const EXPOSE_PLACEHOLDERS: i8 = 2;

/// The calling thread only: lower processor, disk and memory priority. Returns
/// 0, or an error code.
pub fn set_background_qos() -> i32 {
    // SAFETY: the handle of the calling thread is a constant that needs no close.
    match unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) } {
        Ok(()) => 0,
        Err(e) => nofollow::code_of(&e),
    }
}

/// Makes the attributes of cloud files visible to this thread, so the reader
/// can leave them alone. Not 0: they are hidden, and nothing may be scanned.
pub fn forbid_materialisation() -> i32 {
    // SAFETY: changes one number of the calling thread. It returns the former
    // mode, or a negative error.
    let former = unsafe { RtlSetThreadPlaceholderCompatibilityMode(EXPOSE_PLACEHOLDERS) };
    if former < 0 { former.into() } else { 0 }
}

/// Whether this thread sees which files are in the cloud.
pub fn cloud_files_are_visible() -> bool {
    // SAFETY: reads one number of the calling thread.
    let mode = unsafe { RtlQueryThreadPlaceholderCompatibilityMode() };
    mode == EXPOSE_PLACEHOLDERS
}

/// The calling thread's CPU time; zero when it cannot be read.
pub fn thread_cpu() -> Duration {
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: the handle of the calling thread is a constant; the four
    // out-pointers are valid.
    let read = unsafe { GetThreadTimes(GetCurrentThread(), created, exited, kernel, user) };
    if read.is_err() {
        return Duration::ZERO;
    }
    let units = |t: &FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // In units of 100 ns.
    Duration::from_nanos((units(&times[2]) + units(&times[3])).saturating_mul(100))
}

/// A moment on the clock that stops during sleep. `Instant` does not here.
#[derive(Clone, Copy, Debug)]
pub struct Awake(Duration);

impl Awake {
    pub fn now() -> Self {
        Self(awake_time())
    }

    pub fn elapsed(&self) -> Duration {
        awake_time().saturating_sub(self.0)
    }
}

/// The folders that WSL says its disks are in, as the registry has them. Any
/// error means no WSL.
pub fn wsl_base_paths() -> Vec<String> {
    let Ok(root) = CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Lxss") else {
        return Vec::new();
    };
    let Ok(keys) = root.keys() else {
        return Vec::new();
    };
    keys.filter_map(|name| root.open(name).ok()?.get_string("BasePath").ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::ERROR_THREAD_MODE_ALREADY_BACKGROUND;

    use super::*;

    #[test]
    fn awake_goes_forward() {
        let start = Awake::now();
        std::thread::sleep(Duration::from_millis(50));
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_millis(20), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(30), "{elapsed:?}");
    }

    /// On its own thread: the mode stays until the thread ends.
    #[test]
    fn background_mode_is_on() {
        std::thread::spawn(|| {
            assert_eq!(set_background_qos(), 0);
            // Only a thread that is in background mode gets this answer.
            let again = ERROR_THREAD_MODE_ALREADY_BACKGROUND.0 as i32;
            assert_eq!(set_background_qos(), again);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn cpu_clock_moves() {
        super::super::reader_tests::assert_cpu_clock_moves();
    }

    #[test]
    fn cloud_files_become_visible() {
        std::thread::spawn(|| {
            assert_eq!(forbid_materialisation(), 0);
            assert!(cloud_files_are_visible());
            // Twice is no error: it answers the former mode, 2.
            assert_eq!(forbid_materialisation(), 0);
        })
        .join()
        .unwrap();
    }
}
