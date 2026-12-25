//! The apps that a Linux desktop knows (SPEC-0032 §3.7): the desktop entries of
//! all folders, found by program and by unit.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::desktop_linux::{DesktopEntry, parse};
use super::hosts_linux::is_dev_host;
use super::install_linux::{Folders, snap_folder};
use super::place::{file_name, stem};
use super::units_linux::{self, is_flatpak};

/// The kernel cuts the name of a process to this many bytes.
pub const CUT: usize = 15;

/// PURE: the entries, indexed. The first entry with an id wins.
#[derive(Default)]
pub struct Apps {
    entries: Vec<DesktopEntry>,
    by_id: HashMap<String, usize>,
    by_program: HashMap<String, usize>,
    /// `None`: it holds the programs of several apps, so it belongs to none.
    by_folder: HashMap<String, Option<usize>>,
    /// By the name of a process that has just started.
    by_name: HashMap<String, usize>,
    /// Scripts in a shared folder (`/usr/bin/firefox`), by name.
    by_script: HashMap<String, usize>,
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

impl Unit<'_> {
    pub fn is_flatpak(&self) -> bool {
        matches!(self, Self::Cgroup(unit) if is_flatpak(unit))
    }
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
            let entries = &apps.entries;
            let other = |first: &mut Option<usize>| {
                first.take_if(|first| entries[*first].program != entries[i].program);
            };
            if let Some(folder) = folders.install_folder(program) {
                let folder = apps.by_folder.entry(folder.to_owned());
                folder.and_modify(other).or_insert(Some(i));
            } else if entries[i].script {
                let script = stem(file_name(program, '/')).to_owned();
                apps.by_script.entry(script).or_insert(i);
            }
            let name = cut(file_name(program, '/')).to_owned();
            apps.by_name.entry(name).or_insert(i);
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

    /// Rule 6: the entry with this program, else the one with the nearest install
    /// folder around it, else the one whose script has the name of the program
    /// (`/usr/lib64/firefox/firefox`) or of its folder.
    pub fn by_program(&self, path: &str, folders: &Folders) -> Option<Found<'_>> {
        let found = |i: usize, exact| Found {
            entry: &self.entries[i],
            exact,
        };
        if let Some(&i) = self.by_program.get(path) {
            return Some(found(i, true));
        }
        let name = stem(file_name(path, '/'));
        let mut folder = path;
        while let Some((up, _)) = folder.rsplit_once('/') {
            folder = up;
            if let Some(&owner) = self.by_folder.get(folder) {
                let i = owner?;
                let program = self.entries[i].program.as_deref()?.to_str()?;
                let same_name = stem(file_name(program, '/')) == name;
                let same_folder = program.rsplit_once('/').map(|(f, _)| f)
                    == path.rsplit_once('/').map(|(f, _)| f);
                return Some(found(i, same_name && same_folder));
            }
        }
        // Not what a person built or unpacked: that is another copy.
        let script = |name: &str| self.by_script.get(name).copied();
        let named = script(name).filter(|_| folders.is_installed(path));
        named
            .map(|i| found(i, true))
            .or_else(|| script(folders.maker(path)?).map(|i| found(i, false)))
    }

    /// Rule 6 for a process whose file says nothing: a script has the name of
    /// its file, and a program that hides its path still has a name.
    pub fn by_name(&self, name: &str) -> Option<Found<'_>> {
        let &i = self.by_name.get(name)?;
        let entry = &self.entries[i];
        Some(Found { entry, exact: true })
    }

    /// The same for a script. Every game of GOG starts with a `start.sh`: a name
    /// that two of them have says nothing.
    pub fn by_script_name(&self, name: &str) -> Option<Found<'_>> {
        let found = self.by_name(name).filter(|found| found.entry.script)?;
        let same = |e: &&DesktopEntry| {
            let program = e.program.as_deref().and_then(Path::to_str);
            program.is_some_and(|path| cut(file_name(path, '/')) == name)
        };
        let mut all = self.entries.iter().filter(|e| e.script).filter(same);
        all.all(|e| e.program == found.entry.program)
            .then_some(found)
    }

    pub fn entry(&self, id: &str) -> Option<&DesktopEntry> {
        Some(&self.entries[*self.by_id.get(id)?])
    }

    /// A terminal or a code editor: by the list, or by the categories of its entry.
    pub fn is_dev_host(&self, id: &str) -> bool {
        is_dev_host(id) || self.entry(id).is_some_and(|entry| entry.dev_host)
    }

    /// Rule 8: the entry that the unit names. The path of a snap says more than
    /// the unit of another app, in which it was started.
    pub fn by_unit<'a>(
        &self,
        cgroup: Option<&'a str>,
        path: Option<&'a str>,
    ) -> Option<(&DesktopEntry, Unit<'a>)> {
        let in_cgroup = cgroup.into_iter().flat_map(units_linux::parts);
        let in_cgroup = in_cgroup.into_iter().find_map(|(part, unit)| {
            let mut ids = units_linux::ids(part).into_iter();
            let i = ids.find_map(|id| self.by_id.get(&id))?;
            Some((&self.entries[*i], Unit::Cgroup(unit)))
        });
        let folder = path.and_then(snap_folder);
        let of_snap = folder.and_then(|folder| {
            let snap = file_name(folder, '/');
            let known = in_cgroup.filter(|(entry, _)| is_of_snap(&entry.id, snap));
            known.or_else(|| Some((self.snap(snap)?, Unit::Snap(folder))))
        });
        of_snap.or(in_cgroup)
    }

    /// `<snap>_<app>`: the app is mostly called like its snap.
    fn snap(&self, snap: &str) -> Option<&DesktopEntry> {
        self.entry(&format!("{snap}_{snap}")).or_else(|| {
            let of_snap = self.entries.iter().filter(|e| is_of_snap(&e.id, snap));
            of_snap.min_by_key(|e| (e.no_display, &e.id))
        })
    }
}

/// The entry `id` belongs to the snap.
pub fn is_of_snap(id: &str, snap: &str) -> bool {
    id.split_once('_').is_some_and(|(of, _)| of == snap)
}

/// The start of `name` that a process keeps.
pub fn cut(name: &str) -> &str {
    let mut end = name.len().min(CUT);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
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
