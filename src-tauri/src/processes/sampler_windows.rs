//! The process snapshot on Windows (SPEC-0032 §3.2, §3.3), with the `new` and
//! `refresh` of macOS. Runs on the sampler thread only.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Instant;

use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_RoamingAppData,
};

use super::aggregate::{Footprint, RawProc, Responsible};
use super::assemble::{Cost, Reading, log_refresh, snapshot};
use super::classify_windows::{WindowsProc, places, row_name};
use super::ffi::{self, Identity, NtList};
use super::install_windows::Folders;
use super::names_windows;
use super::nt_windows::{NtLayout, NtProc, agrees};
use super::place::Facts;
use super::{ProcessSnapshot, cpu_raw, should_refresh};
use crate::privacy::bases::known;

#[derive(Debug)]
pub enum ProcessError {
    /// Neither the list nor the documented calls gave a memory figure.
    NoFigures,
    CpuCount,
    WindowsFolder,
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoFigures => "no call gives the private working set",
            Self::CpuCount => "logical CPU count unavailable",
            Self::WindowsFolder => "the Windows folder is unknown",
        })
    }
}

/// Where the processes come from.
pub enum Source {
    List(NtList),
    /// The fallback of §3.3: once chosen, it stays for the whole run.
    Documented,
}

impl Source {
    /// The list, if it agrees with the documented calls about ourselves. Else
    /// those calls, if they have the figure: an older Windows leaves it at 0.
    pub fn new() -> Result<Self, ProcessError> {
        let mut list = NtList::new();
        if list.read().is_ok_and(|procs| knows_us(&procs)) {
            return Ok(Self::List(list));
        }
        if !documented().is_some_and(|procs| knows_us(&procs)) {
            return Err(ProcessError::NoFigures);
        }
        warn_fallback();
        Ok(Self::Documented)
    }

    pub fn read(&mut self) -> Option<Vec<NtProc>> {
        if let Self::List(list) = self {
            match list.read() {
                Ok(procs) => return Some(procs),
                Err(NtLayout) => {
                    warn_fallback();
                    *self = Self::Documented;
                }
            }
        }
        documented()
    }
}

fn warn_fallback() {
    log::warn!("processes: the list of the system is not usable; using the documented calls");
}

fn documented() -> Option<Vec<NtProc>> {
    let procs = ffi::documented();
    procs
        .inspect_err(|e| log::warn!("processes: no snapshot: {:#x}", e.code().0))
        .ok()
}

fn knows_us(procs: &[NtProc]) -> bool {
    let me = i32::try_from(std::process::id()).ok();
    let start = ffi::own_start();
    me.zip(start)
        .is_some_and(|(pid, start)| agrees(procs, pid, start))
}

/// Kept per `(pid, start)`; a reused pid has a new start.
struct Known {
    start: u64,
    identity: Identity,
    cpu_ms: u64,
    at: Instant,
}

pub struct ProcessSampler {
    source: Source,
    known: HashMap<i32, Known>,
    folders: Folders,
    names: Names,
    self_pid: i32,
    logical_cpus: u32,
    last_refresh: Option<Instant>,
    cost: Cost,
}

impl ProcessSampler {
    /// Chooses the source and runs the priming refresh (no snapshot).
    pub fn new() -> Result<Self, ProcessError> {
        let mut sampler = Self {
            source: Source::new()?,
            known: HashMap::new(),
            folders: folders().ok_or(ProcessError::WindowsFolder)?,
            names: Names::default(),
            // No Windows pid is that large; 0 is never listed.
            self_pid: i32::try_from(std::process::id()).unwrap_or(0),
            logical_cpus: ffi::logical_cpus().ok_or(ProcessError::CpuCount)?,
            last_refresh: None,
            cost: Cost::default(),
        };
        sampler.collect().ok_or(ProcessError::NoFigures)?;
        Ok(sampler)
    }

    /// `None` when refused by the 200 ms guard, or when every call failed.
    pub fn refresh(&mut self, used_bytes: u64) -> Option<ProcessSnapshot> {
        if !should_refresh(self.last_refresh, Instant::now()) {
            return None;
        }
        let started = Instant::now();
        let (procs, windowed) = self.collect()?;
        let names = &mut self.names;
        let places = places(&windowed, self.self_pid, &self.folders, &mut |p| {
            names.of(p)
        });
        let windows = windowed.iter().filter(|p| p.facts.window);
        let reading = Reading {
            started,
            procs,
            places,
            windows: windows.map(|p| p.facts.pid).collect(),
            // A process of Windows has no name but that of its file.
            names: HashMap::new(),
        };
        let snap = snapshot(reading, used_bytes, self.logical_cpus);
        log_refresh(&mut self.cost, &snap);
        Some(snap)
    }

    fn collect(&mut self) -> Option<(Vec<RawProc>, Vec<WindowsProc>)> {
        let list = self.source.read()?;
        let now = Instant::now();
        self.last_refresh = Some(now);
        let windows: HashSet<i32> = crate::top_windows::list().iter().map(|w| w.pid).collect();
        let mut raw = Vec::with_capacity(list.len());
        let mut procs = Vec::with_capacity(list.len());
        for p in list {
            let cpu_ms = p.cpu_100ns / 10_000;
            let before = self.known.remove(&p.pid).filter(|k| k.start == p.start);
            let prev = before.as_ref().map(|k| (k.cpu_ms, k.at));
            let identity = before.map_or_else(|| ffi::identity(&p), |k| k.identity);
            let footprint = match p.private_bytes {
                Some(bytes) if identity.ours => Footprint::Read(bytes),
                _ => Footprint::Unreadable,
            };
            raw.push(RawProc {
                pid: p.pid,
                start: p.start,
                ppid: p.ppid,
                path: identity.path.as_ref().map(PathBuf::from),
                responsible: Responsible::Unsupported,
                footprint,
                cpu_raw: cpu_raw(prev, cpu_ms, now),
                name: p.name.clone(),
            });
            procs.push(WindowsProc {
                facts: Facts {
                    pid: p.pid,
                    ppid: p.ppid,
                    start: p.start,
                    ours: identity.ours,
                    window: windows.contains(&p.pid),
                    name: p.name,
                    path: identity.path.clone(),
                },
                app_id: identity.app_id.clone(),
            });
            let known = Known {
                start: p.start,
                identity,
                cpu_ms,
                at: now,
            };
            self.known.insert(p.pid, known);
        }
        let live: HashSet<i32> = raw.iter().map(|p| p.pid).collect();
        self.known.retain(|pid, _| live.contains(pid));
        Some((raw, procs))
    }
}

/// The folders of this computer and user. Only their names count, so a folder on a
/// server that is off must not hold the first sample.
pub fn folders() -> Option<Folders> {
    let moved = [
        known(&FOLDERID_Desktop),
        known(&FOLDERID_Documents),
        known(&FOLDERID_Downloads),
        known(&FOLDERID_RoamingAppData),
        known(&FOLDERID_LocalAppData),
        Some(std::env::temp_dir()),
    ];
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let moved: Vec<String> = moved.iter().flatten().map(|path| text(path)).collect();
    let home = dirs::home_dir().map(|path| text(&path));
    Some(Folders::new(
        &ffi::windows_folder()?,
        home.as_deref(),
        &moved,
    ))
}

/// More programs than anybody runs: a limit for a computer that never restarts.
const MAX_NAMES: usize = 1024;

/// The names of programs, read once each, by app id or path.
#[derive(Default)]
struct Names(HashMap<String, String>);

impl Names {
    fn of(&mut self, p: &WindowsProc) -> String {
        let path = p.facts.path.as_deref();
        let Some(key) = p.app_id.as_deref().or(path) else {
            return row_name(None, None, &p.facts);
        };
        if let Some(name) = self.0.get(key) {
            return name.clone();
        }
        let package = p.app_id.as_deref().and_then(names_windows::of_package);
        let description = match package {
            Some(_) => None,
            None => path.and_then(names_windows::description),
        };
        let name = row_name(package.as_deref(), description.as_deref(), &p.facts);
        if self.0.len() >= MAX_NAMES {
            self.0.clear();
        }
        self.0.insert(key.to_owned(), name.clone());
        name
    }
}
