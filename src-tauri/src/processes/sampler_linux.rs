//! The process snapshot on Linux (SPEC-0032 §3.2, §3.4), with the `new` and
//! `refresh` of macOS. Runs on the sampler thread only. It reads `/proc`, but
//! never the command line or the environment of a process.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::aggregate::{Footprint, RawProc, Responsible};
use super::apps_linux::{AppFolders, roots};
use super::assemble::{Cost, Reading, log_refresh, snapshot};
use super::classify_linux::{LinuxProc, Me, places};
use super::install_linux::Folders;
use super::known_linux::shown_names;
use super::place::Facts;
use super::procfs_linux::{self, Stat};
use super::{ProcessSnapshot, cpu_raw, should_refresh};

#[derive(Debug)]
pub enum ProcessError {
    /// `/proc` is missing or has another form.
    Proc,
    /// A constant of the system that `sysconf` does not know.
    System,
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Proc => "/proc is not readable",
            Self::System => "clock tick, page size or CPU count unavailable",
        })
    }
}

/// Kept per `(pid, start)`; a reused pid has a new start.
struct Known {
    start: u64,
    /// The name in `stat` when `identity` was read.
    name: String,
    identity: Identity,
    /// Read twice under this name: a launcher moves a new program into its unit a
    /// moment later.
    settled: bool,
    cpu_ms: u64,
    at: Instant,
}

#[derive(Clone, Default)]
pub struct Identity {
    pub ours: bool,
    pub path: Option<String>,
    pub cgroup: Option<String>,
}

pub struct ProcessSampler {
    system: System,
    me: Me,
    known: HashMap<i32, Known>,
    folders: Folders,
    apps: AppFolders,
    last_refresh: Option<Instant>,
    cost: Cost,
}

/// What does not change while the computer runs.
#[derive(Clone, Copy, Debug)]
pub struct System {
    pub ticks_per_second: u64,
    pub page_bytes: u64,
    pub logical_cpus: u32,
    /// `None`: we are root, and root's processes are the system's.
    pub uid: Option<u32>,
}

impl System {
    pub fn read() -> Result<Self, ProcessError> {
        let status = read(Path::new("/proc/self/status")).map_err(|_| ProcessError::Proc)?;
        let uid = procfs_linux::uid(&status).ok_or(ProcessError::Proc)?;
        let cpus = constant(libc::_SC_NPROCESSORS_ONLN)?;
        Ok(Self {
            ticks_per_second: constant(libc::_SC_CLK_TCK)?,
            page_bytes: constant(libc::_SC_PAGESIZE)?,
            logical_cpus: u32::try_from(cpus).map_err(|_| ProcessError::System)?,
            uid: (uid != 0).then_some(uid),
        })
    }
}

fn constant(name: libc::c_int) -> Result<u64, ProcessError> {
    // SAFETY: no pointer; an unknown name gives -1.
    let value = unsafe { libc::sysconf(name) };
    let value = u64::try_from(value).ok().filter(|&v| v > 0);
    value.ok_or(ProcessError::System)
}

impl ProcessSampler {
    /// Reads the constants and runs the priming refresh (no snapshot).
    pub fn new() -> Result<Self, ProcessError> {
        let get = |name: &str| std::env::var(name).ok();
        let home = dirs::home_dir();
        // The paths of `/proc` have their links resolved.
        let resolved = home
            .as_deref()
            .map(|h| h.canonicalize().unwrap_or(h.into()));
        let folders = Folders::new(resolved.map(|h| h.to_string_lossy().into_owned()));
        let roots = roots(get, home.as_deref().and_then(Path::to_str));
        let languages = crate::i18n::system_languages();
        let appimage = std::env::var_os("APPIMAGE").and_then(|p| Path::new(&p).canonicalize().ok());
        let mut sampler = Self {
            system: System::read()?,
            me: Me {
                pid: i32::try_from(std::process::id()).map_err(|_| ProcessError::System)?,
                appimage: appimage.map(|p| p.to_string_lossy().into_owned()),
            },
            known: HashMap::new(),
            apps: AppFolders::new(roots, languages, folders.clone()),
            folders,
            last_refresh: None,
            cost: Cost::default(),
        };
        sampler.collect().ok_or(ProcessError::Proc)?;
        Ok(sampler)
    }

    /// `None` when refused by the 200 ms guard, or when `/proc` cannot be listed.
    pub fn refresh(&mut self, used_bytes: u64) -> Option<ProcessSnapshot> {
        if !should_refresh(self.last_refresh, Instant::now()) {
            return None;
        }
        let started = Instant::now();
        let (procs, facts) = self.collect()?;
        let places = places(&facts, &self.me, &self.folders, self.apps.current());
        let windows = facts.iter().filter(|p| p.facts.window);
        let reading = Reading {
            started,
            procs,
            places,
            windows: windows.map(|p| p.facts.pid).collect(),
            names: shown_names(&facts),
        };
        let snap = snapshot(reading, used_bytes, self.system.logical_cpus);
        log_refresh(&mut self.cost, &snap);
        Some(snap)
    }

    fn collect(&mut self) -> Option<(Vec<RawProc>, Vec<LinuxProc>)> {
        let pids = pids()?;
        self.last_refresh = Some(Instant::now());
        let windows: HashSet<i32> = crate::x11::list().iter().map(|w| w.pid).collect();
        let mut raw = Vec::with_capacity(pids.len());
        let mut facts = Vec::with_capacity(pids.len());
        for pid in pids {
            let Some((stat, identity, footprint, cpu_raw)) = self.look(pid) else {
                continue;
            };
            raw.push(RawProc {
                pid,
                start: stat.start,
                ppid: Some(stat.ppid),
                path: identity.path.as_ref().map(PathBuf::from),
                responsible: Responsible::Unsupported,
                footprint,
                cpu_raw,
                name: stat.name.clone(),
            });
            facts.push(LinuxProc {
                facts: Facts {
                    pid,
                    ppid: Some(stat.ppid),
                    start: stat.start,
                    ours: identity.ours,
                    window: windows.contains(&pid),
                    name: stat.name,
                    path: identity.path,
                },
                cgroup: identity.cgroup,
                tty: stat.tty,
            });
        }
        let live: HashSet<i32> = raw.iter().map(|p| p.pid).collect();
        self.known.retain(|pid, _| live.contains(pid));
        Some((raw, facts))
    }

    /// One process. `None`: it is gone.
    fn look(&mut self, pid: i32) -> Option<(Stat, Identity, Footprint, f32)> {
        let folder = PathBuf::from(format!("/proc/{pid}"));
        let stat = match stat(&folder) {
            Ok(stat) => stat?,
            Err(Gone) => return None,
        };
        let now = Instant::now();
        let before = self.known.remove(&pid).filter(|k| k.start == stat.start);
        let prev = before.as_ref().map(|k| (k.cpu_ms, k.at));
        let before = before.filter(|k| k.name == stat.name);
        let settled = before.is_some();
        let identity = match before {
            Some(kept) if kept.settled => kept.identity,
            _ => identity(&folder, self.system.uid).ok()?,
        };
        let cpu_ms = stat.cpu_ticks.saturating_mul(1000) / self.system.ticks_per_second;
        let known = Known {
            start: stat.start,
            name: stat.name.clone(),
            identity: identity.clone(),
            settled,
            cpu_ms,
            at: now,
        };
        self.known.insert(pid, known);
        let footprint = match identity.ours {
            true => footprint(&folder, self.system.page_bytes).ok()?,
            false => Footprint::Unreadable,
        };
        Some((stat, identity, footprint, cpu_raw(prev, cpu_ms, now)))
    }
}

/// The process ended. Every other error only means that we may not look.
pub struct Gone;

/// `Ok(None)`: it ended and waits for its parent, or its text is not readable.
pub fn stat(folder: &Path) -> Result<Option<Stat>, Gone> {
    let text = or_gone(read(&folder.join("stat")))?;
    let stat = text.and_then(|text| procfs_linux::stat(&text));
    Ok(stat.filter(|stat| !stat.is_dead()))
}

/// Owner, and for ours the program and the unit.
pub fn identity(folder: &Path, uid: Option<u32>) -> Result<Identity, Gone> {
    let status = or_gone(read(&folder.join("status")))?;
    let owner = status.and_then(|text| procfs_linux::uid(&text));
    if owner.is_none() || owner != uid {
        return Ok(Identity::default());
    }
    // Refused for a program that hides from others, such as Chrome's helpers.
    let link = or_gone(std::fs::read_link(folder.join("exe")))?;
    let path = link.map(|p| procfs_linux::program(&p.to_string_lossy()).to_owned());
    // A kernel may have no control groups; then only the parents tell.
    let cgroup = read(&folder.join("cgroup")).ok();
    Ok(Identity {
        ours: true,
        path,
        cgroup: cgroup.and_then(|text| procfs_linux::cgroup(&text)),
    })
}

pub fn footprint(folder: &Path, page_bytes: u64) -> Result<Footprint, Gone> {
    let text = or_gone(read(&folder.join("statm")))?;
    let pages = text.and_then(|text| procfs_linux::private_pages(&text));
    let bytes = pages.and_then(|pages| pages.checked_mul(page_bytes));
    Ok(bytes.map_or(Footprint::Unreadable, Footprint::Read))
}

fn or_gone<T>(result: io::Result<T>) -> Result<Option<T>, Gone> {
    match result {
        Ok(value) => Ok(Some(value)),
        // `ESRCH`: it ended after the file was opened.
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(Gone),
        Err(e) if e.raw_os_error() == Some(libc::ESRCH) => Err(Gone),
        Err(_) => Ok(None),
    }
}

/// The folders of `/proc` with a number for a name.
fn pids() -> Option<Vec<i32>> {
    let folder = std::fs::read_dir("/proc").ok()?;
    let names = folder.flatten().map(|item| item.file_name());
    Some(
        names
            .filter_map(|name| name.to_str()?.parse().ok())
            .collect(),
    )
}

/// Longer than any file read here.
const MAX_TEXT: u64 = 64 * 1024;

/// A name may hold any bytes, so the text need not be UTF-8.
fn read(file: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)?
        .take(MAX_TEXT)
        .read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
