//! Opening a directory on Windows so that no component of the path may be a
//! reparse point (SPEC-0034 §3.4). There is no fallback: if the system refuses
//! the protection, nothing is measured.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};

use windows::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows::Wdk::Storage::FileSystem::{
    FILE_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_FOR_BACKUP_INTENT, FILE_OPEN_REPARSE_POINT,
    FILE_STAT_INFORMATION, FILE_SYNCHRONOUS_IO_NONALERT, FileStatInformation, NtCreateFile,
    NtQueryInformationByName,
};
use windows::Win32::Foundation::{
    ERROR_FILENAME_EXCED_RANGE, ERROR_INVALID_NAME, ERROR_NOT_SUPPORTED,
    ERROR_REPARSE_POINT_ENCOUNTERED, HANDLE, NTSTATUS, OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE,
    RtlNtStatusToDosError, UNICODE_STRING, WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_TAG_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FileAttributeTagInfo, GetDriveTypeW, GetFileInformationByHandleEx,
    SYNCHRONIZE,
};
use windows::Win32::System::IO::IO_STATUS_BLOCK;
use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;
use windows::core::{HSTRING, PWSTR};

use super::bases::{Style, same_drive};
use crate::storage_scan::parse_windows::is_elsewhere;

/// `C:\`: these characters are never part of a name given to the kernel. The
/// drive letter is itself a link there, which the protection would refuse.
const DRIVE_LENGTH: usize = 3;

fn error(code: WIN32_ERROR) -> i32 {
    code.0 as i32
}

/// The Win32 code of `e`, or its `HRESULT` when it is no Win32 error.
pub fn code_of(e: &windows::core::Error) -> i32 {
    WIN32_ERROR::from_error(e).map_or(e.code().0, error)
}

/// The root of the home's drive, opened once per scan: only a fixed drive.
pub fn open_home(home: &Path) -> Result<OwnedHandle, i32> {
    if !Style::Windows.is_clean(home) {
        return Err(error(ERROR_INVALID_NAME));
    }
    let drive: PathBuf = home.ancestors().last().unwrap_or(home).into();
    // SAFETY: the string ends with a NUL and lives for the call.
    if unsafe { GetDriveTypeW(&HSTRING::from(drive.as_path())) } != DRIVE_FIXED {
        return Err(error(ERROR_NOT_SUPPORTED));
    }
    std::fs::OpenOptions::new()
        .access_mode((FILE_READ_ATTRIBUTES | SYNCHRONIZE).0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
        // Without it a folder does not open at all.
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(&drive)
        .map(OwnedHandle::from)
        .map_err(|e| e.raw_os_error().unwrap_or(error(ERROR_NOT_SUPPORTED)))
}

/// Calls `f` with the name of `path` relative to `base`, the handle of
/// `open_home`. The system refuses a link in any component of it. An error of `f`
/// comes back as a Win32 code.
fn below(
    base: &OwnedHandle,
    home: &Path,
    path: &Path,
    f: impl FnOnce(&OBJECT_ATTRIBUTES) -> NTSTATUS,
) -> Result<(), i32> {
    if !Style::Windows.is_clean(path) || !same_drive(path, home) {
        return Err(error(ERROR_INVALID_NAME));
    }
    let mut name: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .skip(DRIVE_LENGTH)
        .map(|unit| {
            if unit == u16::from(b'/') {
                u16::from(b'\\')
            } else {
                unit
            }
        })
        .collect();
    // The drive itself is never listed.
    if name.is_empty() {
        return Err(error(ERROR_INVALID_NAME));
    }
    let bytes = u16::try_from(name.len() * 2).map_err(|_| error(ERROR_FILENAME_EXCED_RANGE))?;
    let text = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: PWSTR(name.as_mut_ptr()),
    };
    let rc = f(&OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: HANDLE(base.as_raw_handle()),
        ObjectName: &raw const text,
        Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
        ..Default::default()
    });
    if rc.is_err() {
        // SAFETY: only maps a number.
        return Err(unsafe { RtlNtStatusToDosError(rc) } as i32);
    }
    Ok(())
}

/// Opens the directory `path` relative to `base`, the handle of `open_home`,
/// only to list it. Refused: a link in any component, a file, and a folder whose
/// listing may come from a server.
pub fn open_dir_below(base: &OwnedHandle, home: &Path, path: &Path) -> Result<OwnedHandle, i32> {
    let mut handle = HANDLE::default();
    let mut status = IO_STATUS_BLOCK::default();
    below(base, home, path, |attributes| {
        // SAFETY: `base` is open; `attributes` and the text it points to live for
        // the call and have their real lengths; the two out-pointers are valid.
        unsafe {
            NtCreateFile(
                &raw mut handle,
                FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
                attributes,
                &raw mut status,
                None,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                FILE_OPEN,
                FILE_DIRECTORY_FILE
                    | FILE_SYNCHRONOUS_IO_NONALERT
                    | FILE_OPEN_FOR_BACKUP_INTENT
                    | FILE_OPEN_REPARSE_POINT,
                None,
                0,
            )
        }
    })?;
    // SAFETY: the call succeeded, so `handle` is open and nobody else owns it.
    let dir = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    refuse_cloud(&dir)?;
    Ok(dir)
}

/// What the file `path` takes on the disk now, also while another program has it
/// open for itself. The system answers by name and gives no handle (Windows 10
/// 1709 and later). `None`: it did not answer, or the file is a link.
pub fn allocated(base: &OwnedHandle, home: &Path, path: &Path) -> Option<u64> {
    let mut info = FILE_STAT_INFORMATION::default();
    let mut status = IO_STATUS_BLOCK::default();
    below(base, home, path, |attributes| {
        // SAFETY: `base` is open; `attributes` and the text it points to live for
        // the call; `info` is the structure of this class with its real size.
        unsafe {
            NtQueryInformationByName(
                attributes,
                &raw mut status,
                (&raw mut info).cast(),
                size_of::<FILE_STAT_INFORMATION>() as u32,
                FileStatInformation,
            )
        }
    })
    .ok()?;
    u64::try_from(info.AllocationSize).ok()
}

/// Listing a cloud folder can already contact its server, so it is closed
/// unread.
fn refuse_cloud(dir: &OwnedHandle) -> Result<(), i32> {
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: `dir` is open, and `info` is the structure of this class with its
    // real size.
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(dir.as_raw_handle()),
            FileAttributeTagInfo,
            (&raw mut info).cast(),
            size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    }
    .map_err(|e| code_of(&e))?;
    if is_elsewhere(info.FileAttributes) {
        return Err(error(ERROR_REPARSE_POINT_ENCOUNTERED));
    }
    Ok(())
}
