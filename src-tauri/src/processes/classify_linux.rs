//! PURE: which row a process of Linux goes to (SPEC-0032 §3.5).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::aggregate::Row;
use super::apps_linux::{Apps, Found, Unit};
use super::desktop_linux::DesktopEntry;
use super::hosts_linux::is_dev_host;
use super::install_linux::{Folders, game_folder, program_key, snap_folder};
use super::place::{Facts, Place, Program, Walk, file_name, is_inside, own_row, self_row, stem};
use super::system_names_linux::{is_session, is_system};
use super::units_linux::{in_session, in_session_bus, in_terminal_tab, is_in};

const SEP: char = '/';

/// Programs that work for the one that started them (rule 3).
const HELPERS: [&str; 6] = [
    "WebKitWebProcess",
    "WebKitNetworkProcess",
    "WebKitGPUProcess",
    "bwrap",
    "xdg-dbus-proxy",
    "steamwebhelper",
];
/// The kernel cuts the name of a process to this many bytes.
const CUT: usize = 15;

/// One process with what only Linux knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinuxProc {
    pub facts: Facts,
    /// Its cgroup path, which holds the names of its units (§3.7).
    pub cgroup: Option<String>,
}

/// Breathbar itself.
#[derive(Clone, Debug, Default)]
pub struct Me {
    pub pid: i32,
    /// The AppImage that Breathbar runs from, links resolved: another process
    /// of that file serves our files, and without it we crash.
    pub appimage: Option<String>,
}

/// The place of each process by pid.
pub fn places(procs: &[LinuxProc], me: &Me, folders: &Folders, apps: &Apps) -> HashMap<i32, Place> {
    let mut walk = Walk::new(procs.iter().map(|p| &p.facts));
    let known: Vec<Known> = procs.iter().map(|p| Known::new(p, apps)).collect();
    let helper: Vec<bool> = known.iter().map(Known::is_helper).collect();
    let mut window: Vec<bool> = procs.iter().map(|p| p.facts.window).collect();
    walk.lend_windows(&mut window, &helper);
    let session = session_starters(&walk, &known);
    for i in walk.order() {
        let case = Case {
            i,
            walk: &walk,
            known: &known,
            helper: &helper,
            window: &window,
            session: session[i],
            folders,
        };
        let place = case.place(me);
        walk.set(i, place);
    }
    walk.finish()
}

/// What started a program that holds the session, and all above it. Not when an
/// app is among them: that one opened a second desktop in a window.
fn session_starters(walk: &Walk, known: &[Known]) -> Vec<bool> {
    let mut out = vec![false; known.len()];
    for i in (0..known.len()).filter(|&i| known[i].ours() && known[i].is_named(is_session)) {
        let is_app = |a: usize| known[a].entry.is_some() || known[a].unit.is_some();
        if !walk.ancestors(i).any(is_app) {
            walk.ancestors(i).for_each(|a| out[a] = true);
        }
    }
    out
}

/// One process with what the desktop entries say about it.
struct Known<'a> {
    proc: &'a LinuxProc,
    path: Option<&'a str>,
    /// The file name, else the name of the process.
    program: &'a str,
    entry: Option<Found<'a>>,
    unit: Option<(&'a DesktopEntry, Unit<'a>)>,
}

impl<'a> Known<'a> {
    fn new(proc: &'a LinuxProc, apps: &'a Apps) -> Self {
        let path = proc.facts.path.as_deref();
        let ours = proc.facts.ours;
        Self {
            proc,
            path,
            program: path.map_or(&proc.facts.name, |path| file_name(path, SEP)),
            entry: path.filter(|_| ours).and_then(|path| apps.by_program(path)),
            unit: ours
                .then(|| apps.by_unit(proc.cgroup.as_deref(), path))
                .flatten(),
        }
    }

    fn ours(&self) -> bool {
        self.proc.facts.ours
    }

    /// Its file, or its process: a Python program has only its own process name.
    fn is_named(&self, matches: fn(&str) -> bool) -> bool {
        matches(self.program) || matches(&self.proc.facts.name)
    }

    /// Rule 3. The system refuses the path of Chrome's and Electron's helpers.
    /// One that has a window, or a unit of an app, can stand for itself.
    fn is_helper(&self) -> bool {
        let named = |h: &str| self.program == h || (h.len() > CUT && self.program == &h[..CUT]);
        if HELPERS.into_iter().any(named) {
            return true;
        }
        let in_app = self.unit.is_some_and(|(app, _)| !is_dev_host(&app.id));
        self.ours() && self.path.is_none() && !self.proc.facts.window && !in_app
    }

    fn is_in(&self, unit: Unit) -> bool {
        match unit {
            Unit::Cgroup(unit) => self.proc.cgroup.as_deref().is_some_and(|c| is_in(c, unit)),
            Unit::Snap(folder) => self.path.is_some_and(|p| is_inside(p, folder, SEP)),
        }
    }
}

/// The process `i` while its place is looked for.
struct Case<'a> {
    i: usize,
    walk: &'a Walk,
    known: &'a [Known<'a>],
    helper: &'a [bool],
    window: &'a [bool],
    /// It started the session.
    session: bool,
    folders: &'a Folders,
}

impl Case<'_> {
    /// The rules of §3.5, in their order.
    fn place(&self, me: &Me) -> Place {
        let p = &self.known[self.i];
        if !p.ours() {
            return Place::System;
        }
        if p.proc.facts.pid == me.pid || (p.path.is_some() && p.path == me.appimage.as_deref()) {
            return Place::App(self_row(self.icon()));
        }
        if let Some(place) = self.helped() {
            return place;
        }
        if self.is_system() {
            return Place::System;
        }
        let row = self
            .same_folder()
            .or_else(|| self.by_program())
            .or_else(|| self.by_unit())
            .or_else(|| self.of_a_terminal())
            .unwrap_or_else(|| self.own_program());
        Place::App(row)
    }

    fn icon(&self) -> Option<PathBuf> {
        let p = &self.known[self.i];
        let entry = p.entry.map(|found| found.entry.file.clone());
        entry.or_else(|| p.path.map(PathBuf::from))
    }

    /// Rule 3. The outer `bwrap` of a Flatpak has only the session above it: its
    /// unit says whose it is, and the helpers below follow it.
    fn helped(&self) -> Option<Place> {
        if !self.helper[self.i] {
            return None;
        }
        let place = self.walk.above_helpers(self.i, self.helper);
        let Some((_, unit)) = self.known[self.i].unit else {
            return place;
        };
        place.filter(|place| *place != Place::System).or_else(|| {
            let parent = self.walk.ancestors(self.i).next()?;
            let follows = self.helper[parent] && self.known[parent].is_in(unit);
            Some(Place::App(
                self.walk.row(parent).filter(|_| follows)?.clone(),
            ))
        })
    }

    /// Rule 4.
    fn is_system(&self) -> bool {
        let p = &self.known[self.i];
        let cgroup = p.proc.cgroup.as_deref().unwrap_or("");
        let started_by_bus = p.entry.is_some() && in_session_bus(cgroup);
        self.session || p.is_named(is_system) || (in_session(cgroup) && !started_by_bus)
    }

    /// Rule 5. Not for a program with an entry of its own: a native Wayland
    /// window is unknown, and an IDE is still no part of JetBrains Toolbox.
    fn same_folder(&self) -> Option<Row> {
        let program = |i: usize| {
            let p = &self.known[i];
            let stem = stem(p.program);
            p.path.map(|path| Program { path, stem })
        };
        let install_folder = |path| self.folders.install_folder(path);
        let window = self.window[self.i];
        let row = self
            .walk
            .same_folder(self.i, window, SEP, program, install_folder)?;
        let own = self.known[self.i].entry.filter(|found| found.exact);
        let other = own.is_some_and(|found| found.entry.id.to_lowercase() != row.key);
        (!other).then_some(row)
    }

    /// Rule 6. A neighbour in the folder of an app does not count when that app
    /// started it and both have a window: rule 5 has just let go of it.
    fn by_program(&self) -> Option<Row> {
        let found = self.known[self.i].entry?;
        if self.is_game_outside(found.entry.program.as_deref().and_then(Path::to_str)) {
            return None;
        }
        let row = entry_row(found.entry);
        let let_go = !found.exact
            && self
                .other_windows_above()
                .any(|a| self.walk.row(a).is_some_and(|r| r.key == row.key));
        (!let_go).then_some(row)
    }

    /// The ancestors with a window and another file name, if this one has a window.
    fn other_windows_above(&self) -> impl Iterator<Item = usize> {
        let me = stem(self.known[self.i].program);
        self.walk
            .ancestors(self.i)
            .filter(|_| self.window[self.i])
            .filter(move |&a| self.window[a] && stem(self.known[a].program) != me)
    }

    /// Rule 7.
    fn by_unit(&self) -> Option<Row> {
        let p = &self.known[self.i];
        let (entry, unit) = p.unit?;
        if self.is_game_outside(entry.program.as_deref().and_then(Path::to_str)) {
            return None;
        }
        if is_dev_host(&entry.id) {
            return match (self.is_host(entry, unit), self.window[self.i]) {
                (true, _) => Some(entry_row(entry)),
                (false, false) => self.own(),
                (false, true) => None,
            };
        }
        let let_go = self
            .other_windows_above()
            .any(|a| self.known[a].is_in(unit));
        (!let_go).then(|| entry_row(entry))
    }

    /// The terminal or editor itself, in its own unit.
    fn is_host(&self, entry: &DesktopEntry, unit: Unit) -> bool {
        let p = &self.known[self.i];
        if p.proc.cgroup.as_deref().is_some_and(in_terminal_tab) {
            return false;
        }
        let snap = entry.id.split_once('_').map(|(snap, _)| snap);
        let in_snap = |path| snap_folder(path).is_some_and(|f| snap == Some(file_name(f, SEP)));
        p.path
            .is_some_and(|path| path.starts_with("/app/") || in_snap(path))
            || self
                .walk
                .order()
                .into_iter()
                .find(|&j| self.starts(j, unit))
                == Some(self.i)
    }

    /// `j` is in the unit and its parent is not. The oldest one is the program
    /// that the unit was made for. The others lost their parent since: a server
    /// that somebody left running in the terminal.
    fn starts(&self, j: usize, unit: Unit) -> bool {
        let parent = self.walk.ancestors(j).next();
        self.known[j].is_in(unit) && !parent.is_some_and(|a| self.known[a].is_in(unit))
    }

    /// Rule 8.
    fn of_a_terminal(&self) -> Option<Row> {
        if self.window[self.i] {
            return None;
        }
        // Rows with an id come from an entry; Breathbar's own starts nothing.
        let with_entry = |a: usize| {
            let row = self.walk.row(a)?;
            Some((a, row, row.bundle_id.as_deref()?))
        };
        let mut above = self.walk.ancestors(self.i).filter_map(with_entry);
        let (nearest, row, id) = above.next()?;
        if is_dev_host(id) {
            return self.own();
        }
        let terminal_above = above.any(|(_, _, id)| is_dev_host(id));
        if !terminal_above {
            return None;
        }
        if self.is_game_outside(self.known[nearest].path) {
            return self.own();
        }
        self.known[self.i].path.map(|_| row.clone())
    }

    /// A Steam game that `other` is not a part of.
    fn is_game_outside(&self, other: Option<&str>) -> bool {
        let game = self.known[self.i].path.and_then(game_folder);
        game.is_some_and(|game| !other.is_some_and(|path| is_inside(path, game, SEP)))
    }

    fn own(&self) -> Option<Row> {
        let p = &self.known[self.i];
        p.path.map(|path| own_row(&program_key(path), p.program))
    }

    /// Rule 9.
    fn own_program(&self) -> Row {
        let p = &self.known[self.i];
        Row {
            key: p
                .path
                .map_or_else(|| format!("name:{}", p.program), program_key),
            name: p.program.to_owned(),
            bundle_id: None,
            bundle_path: Some(PathBuf::from(p.path.unwrap_or(p.program))),
            own_row: false,
        }
    }
}

fn entry_row(entry: &DesktopEntry) -> Row {
    Row {
        key: entry.id.to_lowercase(),
        name: entry.name.clone(),
        bundle_id: Some(entry.id.clone()),
        bundle_path: Some(entry.file.clone()),
        own_row: false,
    }
}

#[cfg(test)]
#[path = "classify_linux_tests.rs"]
mod tests;
