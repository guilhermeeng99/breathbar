//! Opening a directory on Windows so that no component of the path may be a
//! reparse point (SPEC-0034 §3.4). There is no fallback: if the system refuses
//! the protection, nothing is measured.

use std::os::windows::io::OwnedHandle;
use std::path::Path;

use windows::Win32::Foundation::ERROR_NOT_SUPPORTED;

/// The root of the home's drive, opened once per scan.
// SPEC-0034 fills this: only a fixed drive.
pub fn open_home(_home: &Path) -> Result<OwnedHandle, i32> {
    Err(ERROR_NOT_SUPPORTED.0 as i32)
}

/// Opens the directory `path` relative to `base`, the handle of `open_home`.
// SPEC-0034 fills this: `NtCreateFile` with `OBJ_DONT_REPARSE`.
pub fn open_dir_below(_base: &OwnedHandle, _home: &Path, _path: &Path) -> Result<OwnedHandle, i32> {
    Err(ERROR_NOT_SUPPORTED.0 as i32)
}
