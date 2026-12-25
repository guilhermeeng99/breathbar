//! The scan thread on Linux (SPEC-0034 §3.7).

use std::io::Error;

/// Of `linux/ioprio.h`: one thread, and the idle class above its 13 bits of
/// priority inside the class.
const IOPRIO_WHO_PROCESS: libc::c_int = 1;
const IOPRIO_IDLE: libc::c_int = 3 << 13;

fn errno() -> i32 {
    Error::last_os_error().raw_os_error().unwrap_or(libc::EIO)
}

/// The calling thread only: idle processor time and idle disk time. Returns 0,
/// or the error of the first call that failed; the other one is still made.
pub fn set_background_qos() -> i32 {
    let param = libc::sched_param { sched_priority: 0 };
    // SAFETY: `param` is valid for the call; 0 is the calling thread.
    let cpu = match unsafe { libc::sched_setscheduler(0, libc::SCHED_IDLE, &raw const param) } {
        0 => 0,
        _ => errno(),
    };
    // SAFETY: three numbers, no pointer; 0 is the calling thread.
    let disk = match unsafe {
        libc::syscall(
            libc::SYS_ioprio_set,
            IOPRIO_WHO_PROCESS,
            0 as libc::c_int,
            IOPRIO_IDLE,
        )
    } {
        0 => 0,
        _ => errno(),
    };
    if cpu != 0 { cpu } else { disk }
}

/// Cloud folders are FUSE mounts, and the reader refuses mounts.
pub fn forbid_materialisation() -> i32 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On its own thread: the class stays until the thread ends.
    #[test]
    fn background_mode_is_on() {
        std::thread::spawn(|| {
            assert_eq!(set_background_qos(), 0);
            // SAFETY: reads the class of the calling thread.
            let class = unsafe { libc::sched_getscheduler(0) };
            assert_eq!(class, libc::SCHED_IDLE);
            // SAFETY: two numbers, no pointer; 0 is the calling thread.
            let disk = unsafe {
                libc::syscall(libc::SYS_ioprio_get, IOPRIO_WHO_PROCESS, 0 as libc::c_int)
            };
            assert_eq!(disk, libc::c_long::from(IOPRIO_IDLE));
        })
        .join()
        .unwrap();
        // The other threads keep theirs.
        // SAFETY: reads the class of the calling thread.
        assert_eq!(unsafe { libc::sched_getscheduler(0) }, libc::SCHED_OTHER);
    }

    #[test]
    fn cpu_clock_moves() {
        super::super::reader_tests::assert_cpu_clock_moves();
    }
}
