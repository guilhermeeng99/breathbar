//! The scan thread on Windows (SPEC-0034 §3.7).

use std::path::PathBuf;
use std::time::Duration;

use windows::Win32::Foundation::ERROR_NOT_SUPPORTED;

use crate::sampler::system::awake_time;

/// The calling thread only: lower processor, disk and memory priority. Returns
/// 0, or an error code.
// SPEC-0034 fills this: `THREAD_MODE_BACKGROUND_BEGIN`.
pub fn set_background_qos() -> i32 {
    ERROR_NOT_SUPPORTED.0 as i32
}

/// Makes the attributes of cloud files visible to this thread, so the reader
/// can leave them alone. Not 0: they are hidden, and nothing may be scanned.
// SPEC-0034 fills this: `RtlSetThreadPlaceholderCompatibilityMode`.
pub fn forbid_materialisation() -> i32 {
    ERROR_NOT_SUPPORTED.0 as i32
}

/// The calling thread's CPU time; zero when it cannot be read.
// SPEC-0034 fills this: `GetThreadTimes`.
pub fn thread_cpu() -> Duration {
    Duration::ZERO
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

/// The folders that WSL says its disks are in, as the registry has them.
// SPEC-0034 fills this.
#[allow(dead_code)]
pub fn wsl_base_paths() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_goes_forward() {
        let start = Awake::now();
        std::thread::sleep(Duration::from_millis(50));
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_millis(20), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(30), "{elapsed:?}");
    }
}
