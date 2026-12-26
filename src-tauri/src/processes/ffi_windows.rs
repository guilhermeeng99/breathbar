//! The Windows calls of the process snapshot (SPEC-0032 §3.3): the list, the
//! path and app id of a process, and the documented fallback. Whose process it
//! is: `owner_windows`. Names of programs: `names_windows`.

use std::mem::{offset_of, size_of};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{ERROR_SUCCESS, FILETIME, HANDLE, STATUS_INFO_LENGTH_MISMATCH};
use windows::Win32::Storage::Packaging::Appx::{
    APPLICATION_USER_MODEL_ID_MAX_LENGTH, GetApplicationUserModelId,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows::Win32::System::Threading::{
    ALL_PROCESSOR_GROUPS, GetActiveProcessorCount, GetCurrentProcess, GetProcessTimes, OpenProcess,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;
use windows::core::PWSTR;

use super::install_windows::is_packaged;
use super::nt_windows::{self, FIRST_BUFFER, NtLayout, NtProc, offset};
use super::owner_windows;

// A crate update that moves a field stops the build. The fields inside
// `Reserved1` are covered by `nt_windows::agrees`.
const _: () = {
    type Info = SYSTEM_PROCESS_INFORMATION;
    assert!(size_of::<Info>() == offset::SIZE);
    assert!(offset_of!(Info, NextEntryOffset) == offset::NEXT);
    assert!(offset_of!(Info, Reserved1) == offset::PRIVATE_WORKING_SET);
    assert!(offset_of!(Info, ImageName) == offset::NAME_LENGTH);
    assert!(offset_of!(Info, UniqueProcessId) == offset::PID);
    assert!(offset_of!(Info, Reserved2) == offset::PARENT);
    assert!(offset_of!(Info, SessionId) == offset::SESSION);
    assert!(offset_of!(Info, WorkingSetSize) == offset::WORKING_SET);
};

/// How often a buffer that was too small is made larger.
const TRIES: usize = 5;

/// Every process in one call, with no handle. The buffer is kept.
pub struct NtList {
    /// `u64`, because the system writes 8-byte values into it.
    buf: Vec<u64>,
}

impl NtList {
    pub fn new() -> Self {
        Self::with_buffer(FIRST_BUFFER)
    }

    pub fn with_buffer(bytes: usize) -> Self {
        Self {
            buf: vec![0; bytes / 8],
        }
    }

    pub fn read(&mut self) -> Result<Vec<NtProc>, NtLayout> {
        for _ in 0..TRIES {
            let size = self.buf.len() * 8;
            let size32 = u32::try_from(size).map_err(|_| NtLayout)?;
            let mut needed = 0u32;
            // SAFETY: the buffer is writable for `size32` bytes and aligned to 8;
            // `needed` lives through the call.
            let status = unsafe {
                NtQuerySystemInformation(
                    SystemProcessInformation,
                    self.buf.as_mut_ptr().cast(),
                    size32,
                    &mut needed,
                )
            };
            if status == STATUS_INFO_LENGTH_MISMATCH {
                let next = nt_windows::next_buffer(size, needed as usize).ok_or(NtLayout)?;
                self.buf = vec![0; next.div_ceil(8)];
                continue;
            }
            if status.is_err() {
                log::debug!("processes: the list failed with {:#x}", status.0);
                return Err(NtLayout);
            }
            let base = self.buf.as_ptr();
            // SAFETY: the same memory, initialised at its creation, as bytes; a
            // `u8` needs no alignment and nothing writes to it meanwhile.
            let bytes = unsafe { std::slice::from_raw_parts(base.cast::<u8>(), size) };
            return nt_windows::parse(bytes, base.addr());
        }
        Err(NtLayout)
    }
}

/// The same facts from documented calls, with one handle per process. Those that
/// cannot be opened have no memory figure.
pub fn documented() -> windows::core::Result<Vec<NtProc>> {
    // SAFETY: no pointer; the returned handle is owned below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }?;
    // SAFETY: a valid handle that nothing else closes.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot.0) };
    let handle = HANDLE(snapshot.as_raw_handle());
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut out = Vec::new();
    // SAFETY: the snapshot is open, `entry` is writable and says its size.
    let mut more = unsafe { Process32FirstW(handle, &mut entry) };
    more.clone()?;
    while more.is_ok() {
        out.extend(from_entry(&entry));
        // SAFETY: as above.
        more = unsafe { Process32NextW(handle, &mut entry) };
    }
    Ok(out)
}

fn from_entry(entry: &PROCESSENTRY32W) -> Option<NtProc> {
    let pid = i32::try_from(entry.th32ProcessID).ok().filter(|&p| p > 0)?;
    let process = open(pid);
    let (start, cpu_100ns) = process.as_ref().and_then(times).unwrap_or((0, 0));
    let memory = process.as_ref().and_then(memory);
    Some(NtProc {
        pid,
        ppid: i32::try_from(entry.th32ParentProcessID)
            .ok()
            .filter(|&p| p > 0),
        start,
        cpu_100ns,
        // No session has this number: such a process is not ours.
        session: session(pid).unwrap_or(u32::MAX),
        private_bytes: memory.map(|(private, _)| private),
        working_set: memory.map_or(0, |(_, all)| all),
        name: text(&entry.szExeFile),
    })
}

/// With the right that says least: enough for all that is asked here.
pub fn open(pid: i32) -> Option<OwnedHandle> {
    let pid = u32::try_from(pid).ok()?;
    // SAFETY: no pointer; any pid is allowed.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    // SAFETY: a valid handle that nothing else closes.
    Some(unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

/// Start, and user plus kernel time, in units of 100 ns.
pub fn times(process: &OwnedHandle) -> Option<(u64, u64)> {
    times_of(HANDLE(process.as_raw_handle()))
}

pub fn own_start() -> Option<u64> {
    // SAFETY: a constant that stands for this process; it needs no closing.
    times_of(unsafe { GetCurrentProcess() }).map(|(start, _)| start)
}

fn times_of(process: HANDLE) -> Option<(u64, u64)> {
    let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: the handle is open, and the four values live through the call.
    unsafe { GetProcessTimes(process, &mut start, &mut end, &mut kernel, &mut user) }.ok()?;
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    Some((ticks(start), ticks(user).checked_add(ticks(kernel))?))
}

/// Private working set and working set. A Windows without the update of
/// September 2023 leaves the first one at 0; `nt_windows::agrees` sees it.
pub fn memory(process: &OwnedHandle) -> Option<(u64, u64)> {
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: size,
        ..Default::default()
    };
    // SAFETY: the handle is open; the struct is writable for `size` bytes and
    // starts with the fields of the type that the call is declared with.
    let done = unsafe {
        GetProcessMemoryInfo(
            HANDLE(process.as_raw_handle()),
            (&raw mut counters).cast(),
            size,
        )
    };
    done.ok()?;
    let private = counters.PrivateWorkingSetSize as u64;
    Some((private, counters.WorkingSetSize as u64))
}

pub fn session(pid: i32) -> Option<u32> {
    let mut session = 0u32;
    // SAFETY: `session` lives through the call; any pid is allowed.
    unsafe { ProcessIdToSessionId(u32::try_from(pid).ok()?, &mut session) }.ok()?;
    Some(session)
}

/// What one look at a new process gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub ours: bool,
    pub path: Option<String>,
    pub app_id: Option<String>,
}

/// `p` comes from the list; if its pid names another process by now, it is not
/// ours. The handle is closed at once.
pub fn identity(p: &NtProc) -> Identity {
    let process = open(p.pid).filter(|h| times(h).is_some_and(|(start, _)| start == p.start));
    let Some(process) = process else {
        return Identity::default();
    };
    let path = path(&process);
    Identity {
        ours: owner_windows::is_ours(&process, p.session),
        app_id: path
            .as_deref()
            .filter(|path| is_packaged(path))
            .and_then(|_| app_id(&process)),
        path,
    }
}

/// Same session, same user, no system account, and not elevated unless
/// Breathbar is. A failure means no: quit asks this again before it acts.
#[allow(dead_code)] // for quit (§3.9)
pub fn ours(pid: i32) -> bool {
    let process = open(pid);
    process.is_some_and(|p| session(pid).is_some_and(|session| owner_windows::is_ours(&p, session)))
}

/// The longest path that Windows has.
const MAX_PATH_UNITS: usize = 32_768;

fn path(process: &OwnedHandle) -> Option<String> {
    let mut buf = vec![0u16; MAX_PATH_UNITS];
    let mut len = MAX_PATH_UNITS as u32;
    // SAFETY: the handle is open and the buffer is writable for `len` units.
    let done = unsafe {
        QueryFullProcessImageNameW(
            HANDLE(process.as_raw_handle()),
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };
    done.ok()?;
    let path = String::from_utf16_lossy(buf.get(..len as usize)?);
    (!path.is_empty()).then_some(path)
}

fn app_id(process: &OwnedHandle) -> Option<String> {
    let mut buf = [0u16; APPLICATION_USER_MODEL_ID_MAX_LENGTH as usize];
    let mut len = buf.len() as u32;
    // SAFETY: the handle is open and the buffer is writable for `len` units.
    let status = unsafe {
        GetApplicationUserModelId(
            HANDLE(process.as_raw_handle()),
            &mut len,
            Some(PWSTR(buf.as_mut_ptr())),
        )
    };
    let id = text(&buf);
    (status == ERROR_SUCCESS && !id.is_empty()).then_some(id)
}

/// Logical processors in all groups, as Task Manager counts them.
pub fn logical_cpus() -> Option<u32> {
    // SAFETY: no pointer.
    let count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    (count > 0).then_some(count)
}

/// `C:\Windows`, also for a user of a terminal server.
pub fn windows_folder() -> Option<String> {
    let mut buf = [0u16; 260];
    // SAFETY: the buffer is writable for its length, which the call gets.
    let len = unsafe { GetSystemWindowsDirectoryW(Some(&mut buf)) } as usize;
    // A length beyond the buffer means that it was too small.
    let path = String::from_utf16_lossy(buf.get(..len)?);
    (!path.is_empty()).then_some(path)
}

/// Up to the first 0.
fn text(units: &[u16]) -> String {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}
