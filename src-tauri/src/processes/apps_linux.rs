//! The apps that a Linux desktop knows (SPEC-0032 §3.7): the desktop entries of
//! all folders, found by program and by unit.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::desktop_linux::{DesktopEntry, parse};
use super::install_linux::{Folders, snap_folder};
use super::place::{file_name, stem};
use super::units_linux;

/// PURE: the entries, indexed. The first entry with an id wins.
#[derive(Default)]
pub struct Apps {
    entries: Vec<DesktopEntry>,
    by_id: HashMap<String, usize>,
    by_program: HashMap<String, usize>,
    by_folder: HashMap<String, usize>,
}

/// An entry found by program.
#[derive(Clone, Copy)]
pub struct Found<'a> {
    pub entry: &'a DesktopEntry,
    /// The program of the entry itself, or its other half (`soffice.bin` of
    /// `soffice`); else only a neighbour in its install folder.
    pub exact: bool,
}

/// What holds the processes of one app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit<'a> {
    /// A cgroup and all below it.
    Cgroup(&'a str),
    /// `/snap/<name>`.
    Snap(&'a str),
}

impl Apps {
    pub fn new(entries: Vec<DesktopEntry>, folders: &Folders) -> Self {
        let mut apps = Self {
            entries,
            ..Self::default()
        };
        // The best entry of a program first: its own one and not that of a web
        // app or a single part (`bare`), then one that menus show, then by id.
        let mut order: Vec<usize> = (0..apps.entries.len()).collect();
        order.sort_by_key(|&i| {
            let e = &apps.entries[i];
            (!e.bare, e.no_display, e.id.clone())
        });
        for i in order {
            let Some(program) = apps.entries[i].program.as_deref().and_then(Path::to_str) else {
                continue;
            };
            if let Some(folder) = folders.install_folder(program) {
                apps.by_folder.entry(folder.to_owned()).or_insert(i);
            }
            apps.by_program.entry(program.to_owned()).or_insert(i);
        }
        for (i, e) in apps.entries.iter().enumerate() {
            apps.by_id.entry(e.id.clone()).or_insert(i);
        }
        apps
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Rule 6: the entry with this program, else the one with the nearest
    /// install folder around it.
    pub fn by_program(&self, path: &str) -> Option<Found<'_>> {
        if let Some(&i) = self.by_program.get(path) {
            let entry = &self.entries[i];
            return Some(Found { entry, exact: true });
        }
        let mut folder = path;
        while let Some((up, _)) = folder.rsplit_once('/') {
            folder = up;
            if let Some(&i) = self.by_folder.get(folder) {
                let entry = &self.entries[i];
                let program = entry.program.as_deref()?.to_str()?;
                let same_name = stem(file_name(program, '/')) == stem(file_name(path, '/'));
                let same_folder = program.rsplit_once('/').map(|(f, _)| f)
                    == path.rsplit_once('/').map(|(f, _)| f);
                return Some(Found {
                    entry,
                    exact: same_name && same_folder,
                });
            }
        }
        None
    }

    /// Rule 7: the entry that the unit names, else the snap in the path.
    pub fn by_unit<'a>(
        &self,
        cgroup: Option<&'a str>,
        path: Option<&'a str>,
    ) -> Option<(&DesktopEntry, Unit<'a>)> {
        let in_cgroup = cgroup.into_iter().flat_map(units_linux::parts);
        for (part, unit) in in_cgroup {
            let mut ids = units_linux::ids(part).into_iter();
            if let Some(i) = ids.find_map(|id| self.by_id.get(&id)) {
                return Some((&self.entries[*i], Unit::Cgroup(unit)));
            }
        }
        let folder = snap_folder(path?)?;
        let snap = file_name(folder, '/');
        // `<snap>_<app>`: the app is mostly called like its snap.
        let entry = match self.by_id.get(&format!("{snap}_{snap}")) {
            Some(&i) => &self.entries[i],
            None => {
                let start = format!("{snap}_");
                let of_snap = self.entries.iter().filter(|e| e.id.starts_with(&start));
                of_snap.min_by_key(|e| (e.no_display, &e.id))?
            }
        };
        Some((entry, Unit::Snap(folder)))
    }
}

/// A file larger than this is no desktop entry.
const MAX_FILE: u64 = 256 * 1024;
/// Against a folder that is not what it should be.
const MAX_FILES: usize = 10_000;
/// Wine keeps its entries in `wine/Programs/<maker>/<program>`.
const MAX_DEPTH: usize = 6;

/// Where the entries are, and what was read from there.
pub struct AppFolders {
    roots: Vec<PathBuf>,
    langs: Vec<String>,
    folders: Folders,
    /// Every folder that was read, with its time: a new, removed or renamed
    /// file changes it.
    seen: Vec<(PathBuf, Option<SystemTime>)>,
    apps: Apps,
}

impl AppFolders {
    pub fn new(roots: Vec<PathBuf>, langs: Vec<String>, folders: Folders) -> Self {
        Self {
            roots,
            langs,
            folders,
            seen: Vec::new(),
            apps: Apps::default(),
        }
    }

    /// The index, read again when a folder changed.
    pub fn current(&mut self) -> &Apps {
        let changed = self.seen.iter().any(|(path, time)| modified(path) != *time);
        if self.seen.is_empty() || changed {
            self.read();
        }
        &self.apps
    }

    fn read(&mut self) {
        let mut files = Vec::new();
        self.seen.clear();
        for root in &self.roots {
            list(root, "", 0, &mut files, &mut self.seen);
        }
        let mut ids = HashSet::new();
        let mut entries = Vec::new();
        for (id, file) in files {
            // Also when it is hidden: an entry of the user hides that of the system.
            if !ids.insert(id.clone()) {
                continue;
            }
            let text = read_text(&file);
            entries.extend(text.and_then(|text| parse(&id, &file, &text, &self.langs)));
        }
        self.apps = Apps::new(entries, &self.folders);
        log::debug!("processes: {} desktop entries", self.apps.len());
    }
}

fn modified(folder: &Path) -> Option<SystemTime> {
    folder.metadata().and_then(|m| m.modified()).ok()
}

/// The files below one folder with their ids: `kde/x.desktop` is `kde-x`. A
/// linked file is read (Flatpak links all of its), a linked folder is not.
fn list(
    folder: &Path,
    prefix: &str,
    depth: usize,
    files: &mut Vec<(String, PathBuf)>,
    seen: &mut Vec<(PathBuf, Option<SystemTime>)>,
) {
    // Taken before the files, so that a change meanwhile is seen next time.
    seen.push((folder.to_owned(), modified(folder)));
    let Ok(dir) = std::fs::read_dir(folder) else {
        return;
    };
    for item in dir.flatten() {
        if files.len() >= MAX_FILES {
            return;
        }
        let name = item.file_name();
        let Some(name) = name.to_str() else { continue };
        if item.file_type().is_ok_and(|t| t.is_dir()) {
            if depth < MAX_DEPTH {
                let prefix = format!("{prefix}{name}-");
                list(&item.path(), &prefix, depth + 1, files, seen);
            }
        } else if let Some(id) = name.strip_suffix(".desktop") {
            files.push((format!("{prefix}{id}"), item.path()));
        }
    }
}

/// Only a plain file: a pipe would never end.
fn read_text(file: &Path) -> Option<String> {
    use std::io::Read;
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE)
    {
        return None;
    }
    let mut bytes = Vec::new();
    let file = std::fs::File::open(file).ok()?;
    file.take(MAX_FILE).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// PURE: the folders of §3.7 from the variables of the session. A relative path
/// in them does not count.
pub fn roots(get: impl Fn(&str) -> Option<String>, home: Option<&str>) -> Vec<PathBuf> {
    let set = |name: &str| get(name).filter(|v| !v.is_empty());
    let own = set("XDG_DATA_HOME").or_else(|| home.map(|h| format!("{h}/.local/share")));
    let system = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut data: Vec<String> = own.into_iter().collect();
    data.extend(system.split(':').map(str::to_owned));
    data.extend(home.map(|h| format!("{h}/.local/share/flatpak/exports/share")));
    data.push("/var/lib/flatpak/exports/share".into());
    data.push("/var/lib/snapd/desktop".into());
    let mut out: Vec<PathBuf> = Vec::new();
    for folder in data.iter().filter(|d| d.starts_with('/')) {
        let folder = PathBuf::from(format!("{}/applications", folder.trim_end_matches('/')));
        if !out.contains(&folder) {
            out.push(folder);
        }
    }
    out
}

#[cfg(test)]
#[path = "apps_linux_tests.rs"]
mod tests;
