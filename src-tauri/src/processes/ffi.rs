//! The libc calls of the process snapshot (SPEC-0005 §3.3): `phys_footprint`,
//! the executable path, the private responsibility SPI and the CPU count.

use std::collections::HashSet;
use std::ffi::{OsStr, c_void};
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use super::group::{Footprint, Responsible};

/// Errno values already logged by `footprint` (once per value, at `Debug`).
static LOGGED_ERRNOS: Mutex<Option<HashSet<i32>>> = Mutex::new(None);

/// `proc_pid_rusage(RUSAGE_INFO_V4)` → `ri_phys_footprint`, Activity Monitor's
/// "Memory" column (ADR-0004).
pub fn footprint(pid: i32) -> Footprint {
    let mut ri = MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: `ri` is a zeroed, writable rusage_info_v4, the struct the V4
    // flavour fills; libc types the buffer as `*mut rusage_info_t`, which is
    // itself a `*mut c_void`, so the cast only renames the pointer type.
    let rc = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, ri.as_mut_ptr().cast()) };
    if rc == 0 {
        // SAFETY: rc == 0 means the kernel filled the struct (and it was zeroed).
        return Footprint::Read(unsafe { ri.assume_init() }.ri_phys_footprint);
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::ESRCH) => Footprint::Gone,
        Some(libc::EPERM) => Footprint::Unreadable,
        other => {
            let errno = other.unwrap_or(-1);
            let mut logged = LOGGED_ERRNOS.lock().unwrap_or_else(|p| p.into_inner());
            if logged.get_or_insert_with(HashSet::new).insert(errno) {
                log::debug!("processes: proc_pid_rusage failed with errno {errno}");
            }
            Footprint::Unreadable
        }
    }
}

/// `proc_pidpath`: the executable's absolute path, `None` if the call fails.
pub fn pid_path(pid: i32) -> Option<PathBuf> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: `buf` is writable for exactly the size passed; the kernel writes
    // at most that many bytes and returns the length written.
    let len =
        unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast::<c_void>(), buf.len() as u32) };
    if len <= 0 {
        return None;
    }
    buf.truncate(len as usize);
    Some(PathBuf::from(OsStr::from_bytes(&buf)))
}

type RespFn = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
static RESP: OnceLock<Option<RespFn>> = OnceLock::new();

fn resp_fn() -> Option<RespFn> {
    *RESP.get_or_init(|| {
        let name = c"responsibility_get_pid_responsible_for_pid";
        // SAFETY: dlsym with RTLD_DEFAULT and a NUL-terminated name only looks
        // the symbol up; a missing symbol returns null.
        let sym = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
        if sym.is_null() {
            log::info!("responsibility SPI: missing, grouping falls back to paths");
            return None;
        }
        log::debug!("responsibility SPI: available");
        // SAFETY: the symbol is libsystem's
        // `pid_t responsibility_get_pid_responsible_for_pid(pid_t)`, a C function
        // with exactly the `RespFn` signature; a non-null data pointer from dlsym
        // is a valid function pointer on macOS.
        Some(unsafe { std::mem::transmute::<*mut c_void, RespFn>(sym) })
    })
}

/// The process macOS holds responsible for `pid` (private SPI, via `dlsym`).
pub fn responsible_pid(pid: i32) -> Responsible {
    let Some(f) = resp_fn() else {
        return Responsible::Unsupported;
    };
    // SAFETY: `f` has the declared C signature; it takes any pid and returns
    // ≤ 0 on failure.
    match unsafe { f(pid) } {
        r if r > 0 => Responsible::Pid(r),
        _ => Responsible::Unknown,
    }
}

/// Logical CPUs (`_SC_NPROCESSORS_ONLN`, equal to `hw.logicalcpu`).
pub fn logical_cpus() -> std::io::Result<u32> {
    std::thread::available_parallelism().map(|n| u32::try_from(n.get()).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own_pid() -> i32 {
        std::process::id() as i32
    }

    #[test]
    fn footprint_of_own_pid_is_read() {
        assert!(matches!(footprint(own_pid()), Footprint::Read(n) if n > 0));
    }

    #[test]
    fn footprint_of_launchd_is_unreadable() {
        assert_eq!(footprint(1), Footprint::Unreadable);
    }

    #[test]
    fn footprint_of_a_missing_pid_is_gone() {
        // pid_max on macOS is 99 999.
        assert_eq!(footprint(999_999), Footprint::Gone);
    }

    #[test]
    fn own_path_and_responsible_pid() {
        let path = pid_path(own_pid()).expect("own path");
        assert!(path.is_absolute());
        // AC-6: the symbol resolves on macOS 27.
        assert_ne!(responsible_pid(own_pid()), Responsible::Unsupported);
        assert!(logical_cpus().unwrap() >= 1);
    }

    /// AC-7 step 1: `FP <pid> <bytes>` for every readable process.
    #[test]
    #[ignore = "agent check: compare with `top -l 1 -stats pid,mem`"]
    fn dump_footprints() {
        let mut pids = vec![0i32; 8192];
        // SAFETY: the buffer is writable for the byte size passed.
        let n = unsafe {
            libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * 4) as libc::c_int)
        };
        assert!(n > 0);
        for &pid in &pids[..n as usize] {
            if let Footprint::Read(bytes) = footprint(pid) {
                println!("FP {pid} {bytes}");
            }
        }
    }
}
