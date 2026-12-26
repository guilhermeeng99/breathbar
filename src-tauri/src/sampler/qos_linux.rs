//! The sampler's low priority on Linux (SPEC-0031 §3.7).

/// Of 0 (normal) to 19: enough to give way to the user's programs, and not so
/// much that a busy computer, the one to report, gets no sample.
const NICE: libc::c_int = 5;

/// Lowers the priority of the calling thread. 0 = success, else the errno; a
/// failure is only logged.
pub fn set_utility_qos() -> i32 {
    // SAFETY: no pointer. On Linux "this process" (0) means the calling thread.
    if unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, NICE) } == 0 {
        return 0;
    }
    std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
}
