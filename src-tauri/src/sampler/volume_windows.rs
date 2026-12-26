//! The space of the user's volume on Windows (SPEC-0031 §3.6). One read answers
//! both disk jobs.

use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows::core::PCWSTR;

use super::sysctl::{CollectError, os};

/// `MAX_PATH`, the documented longest answer.
const PATH_LEN: usize = 260;

/// Capacity and space available to this user, in bytes, of the drive that
/// Windows is on: updates and page files need its room.
pub fn read() -> Result<(u64, u64), CollectError> {
    // One more, so that the path always ends with a NUL.
    let mut path = [0u16; PATH_LEN + 1];
    // SAFETY: the call gets the buffer without its last element, with its length.
    let len = unsafe { GetSystemWindowsDirectoryW(Some(&mut path[..PATH_LEN])) } as usize;
    // 0: it failed. More than the buffer: the length it would need.
    if len == 0 || len > PATH_LEN {
        let e = windows::core::Error::from_thread();
        return Err(os("GetSystemWindowsDirectoryW", &e));
    }
    let (mut available, mut capacity) = (0u64, 0u64);
    // SAFETY: a NUL-terminated path and two valid out-pointers. Any folder of
    // the drive is allowed.
    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(path.as_ptr()),
            Some(&mut available),
            Some(&mut capacity),
            None,
        )
    }
    .map_err(|e| os("GetDiskFreeSpaceExW", &e))?;
    if capacity == 0 {
        return Err(CollectError::Parse {
            what: "size of the drive",
        });
    }
    Ok((capacity, available.min(capacity)))
}
