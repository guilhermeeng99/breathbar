//! PURE: which row a process of Linux goes to (SPEC-0032 §3.5). Quit acts on the
//! whole row, so a wrong extra row costs little and a wrong shared one costs a
//! person their work: without good evidence a program gets a row of its own.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use super::aggregate::Row;
use super::apps_linux::{Apps, Found, cut};
use super::below_linux::Below;
use super::desktop_linux::DesktopEntry;
use super::install_linux::Folders;
use super::known_linux::Known;
pub use super::known_linux::LinuxProc;
use super::place::{Place, Program, Walk, own_row, self_row, stem};
use super::runtime::split;
use super::started_linux::Judged;
use super::system_names_linux::{is_session, is_system};
use super::units_linux::{Scope, in_a_starter, in_session};

const SEP: char = '/';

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
    let breathbar = procs.iter().find(|p| p.facts.pid == me.pid);
    let scope = Scope::of(breathbar.and_then(|p| p.cgroup.as_deref()));
    let known: Vec<Known> = procs
        .iter()
        .map(|p| Known::new(p, &scope, folders, apps))
        .collect();
    let serves = |i: usize| {
        let mut above = walk.ancestors(i);
        known[i].is_appimage() && above.next().is_some_and(|a| known[a].is_mounted())
    };
    let helper = (0..known.len()).map(|i| is_helper(&known[i]) || serves(i));
    let helper: Vec<bool> = helper.collect();
    let host = walk.hosts(&helper);
    let mut window: Vec<bool> = procs.iter().map(|p| p.facts.window).collect();
    walk.lend_windows(&mut window, &host);
    walk.lend_to_first_copy(&mut window, |i| stem(known[i].title()));
    let session = session_starters(&walk, &known);
    let below = Below::new(&walk);
    let judged = RefCell::default();
    for i in walk.order() {
        let case = Case {
            i,
            walk: &walk,
            known: &known,
            helper: &helper,
            host: host[i],
            window: &window,
            session: session[i],
            folders,
            apps,
            below: &below,
            judged: &judged,
        };
        let place = case.place(me);
        walk.set(i, place);
    }
    split(&mut walk, |i| {
        let p = &known[i];
        (p.is_runtime() || p.runs().is_some()).then(|| p.key())
    });
    walk.finish()
}

/// Rule 3. The system refuses the path of Chrome's and Electron's helpers. One
/// that has a window can stand for itself. The process that serves the files of an
/// AppImage is a helper too: without it the app crashes.
fn is_helper(p: &Known) -> bool {
    p.is_named_helper() || (p.ours && p.path.is_none() && !p.proc.facts.window)
}

/// What started a program that holds the session, and all above it. Not when an
/// app is among them: that one opened a second desktop in a window.
fn session_starters(walk: &Walk, known: &[Known]) -> Vec<bool> {
    let mut out = vec![false; known.len()];
    for i in (0..known.len()).filter(|&i| known[i].ours && known[i].is_named(is_session)) {
        let is_app = |a: usize| known[a].entry.is_some() || known[a].unit.is_some();
        if !walk.ancestors(i).any(is_app) {
            walk.ancestors(i).for_each(|a| out[a] = true);
        }
    }
    out
}

/// The process `i` while its place is looked for.
pub struct Case<'a> {
    pub i: usize,
    pub walk: &'a Walk,
    pub known: &'a [Known<'a>],
    pub helper: &'a [bool],
    /// The program that `i` helps, if it is a helper.
    host: Option<usize>,
    pub window: &'a [bool],
    /// It started the session.
    session: bool,
    pub folders: &'a Folders,
    pub apps: &'a Apps,
    pub below: &'a Below,
    pub judged: &'a RefCell<Judged>,
}

impl Case<'_> {
    /// The rules of §3.5, in their order. 7 and 8 are in `started_linux.rs`.
    fn place(&self, me: &Me) -> Place {
        let p = &self.known[self.i];
        if !p.ours {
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
        let row = self.same_folder().or_else(|| self.by_program());
        row.map_or_else(|| self.by_start(), Place::App)
    }

    fn icon(&self) -> Option<PathBuf> {
        let p = &self.known[self.i];
        let entry = p.entry.map(|found| found.entry.file.clone());
        entry.or_else(|| p.path.map(PathBuf::from))
    }

    /// Rule 3.
    fn helped(&self) -> Option<Place> {
        if !self.helper[self.i] {
            return None;
        }
        let p = &self.known[self.i];
        if self.is_first_in_sandbox() {
            return Some(Place::System);
        }
        let host = self.host.map(|host| &self.known[host]);
        // The outer `bwrap` of a Flatpak has the session or a terminal above it.
        if let Some((entry, unit)) = p.unit
            && unit.is_flatpak()
            && !host.is_some_and(|host| host.is_in(unit))
        {
            return Some(Place::App(entry_row(entry)));
        }
        let place = self.host.and_then(|host| self.walk.place(host));
        if p.path.is_some() || p.is_named_helper() {
            let app = p.unit.map(|(entry, _)| entry);
            let app = app.filter(|entry| !self.apps.is_dev_host(&entry.id));
            let app = app.map(|entry| Place::App(entry_row(entry)));
            let place = place.cloned();
            return place
                .filter(|p| *p != Place::System || app.is_none())
                .or(app);
        }
        // Without a path it is a helper of the program with its name. Another one
        // may be a program that hides, such as a password manager.
        let host = host?;
        let same_name = p.program == cut(host.program);
        let follows = p.entry.is_none() && p.in_unit_of(host);
        let is_app = |place: &Place| match place {
            Place::App(row) => {
                let id = row.bundle_id.as_deref();
                !row.own_row && !id.is_some_and(|id| self.apps.is_dev_host(id))
            }
            Place::System => false,
        };
        let place = place.filter(|place| same_name || (follows && is_app(place)));
        place.cloned()
    }

    /// The `bwrap` inside a Flatpak, below the one that waits outside. It is the
    /// first process of the sandbox: it ends by itself after the last program and
    /// does not hear `SIGTERM`. Ended by force it takes all with it, so it is in no
    /// row: a game may still run there.
    fn is_first_in_sandbox(&self) -> bool {
        let is_bwrap = |i: usize| self.known[i].program == "bwrap";
        let unit = self.known[self.i].unit;
        let mut above = self.walk.ancestors(self.i);
        unit.is_some_and(|(_, unit)| unit.is_flatpak())
            && is_bwrap(self.i)
            && above.next().is_some_and(is_bwrap)
    }

    /// Rule 4. The session bus and the portal start apps in their own unit.
    fn is_system(&self) -> bool {
        let p = &self.known[self.i];
        let cgroup = p.proc.cgroup.as_deref().unwrap_or("");
        let is_app = || {
            let parent = self.walk.ancestors(self.i).next();
            let folder = p.path.filter(|path| !path.starts_with("/usr/"));
            p.entry.is_some()
                || parent.is_some_and(|parent| self.walk.row(parent).is_some())
                || folder.is_some_and(|path| self.folders.install_folder(path).is_some())
        };
        let started = in_a_starter(cgroup) && is_app();
        self.session || p.is_named(is_system) || (in_session(cgroup) && !started)
    }

    /// Rule 5. Not for a program with an entry of its own: a native Wayland
    /// window is unknown, and an IDE is still no part of JetBrains Toolbox. Not
    /// for what Steam starts each game with either.
    fn same_folder(&self) -> Option<Row> {
        let me = &self.known[self.i];
        let program = |i: usize| {
            let p = &self.known[i];
            let stem = stem(p.program);
            // An app may bring the Java that other programs run in.
            let path = p.path.filter(|_| p.is_java() || !me.is_java());
            path.map(|path| Program { path, stem })
        };
        let install_folder = |path| self.folders.install_folder(path);
        let window = self.window[self.i];
        let row = self
            .walk
            .same_folder(self.i, window, SEP, program, install_folder)?;
        let own = me.entry.filter(|found| found.exact);
        let other = own.is_some_and(|found| found.entry.id.to_lowercase() != row.key);
        (!other && !me.is_reaper()).then_some(row)
    }

    /// Rule 6. A neighbour in the folder of an app does not count when a program of
    /// that app started it and it can be an app too: it has a window, or it is
    /// Java. Rule 5 has just let go of it.
    fn by_program(&self) -> Option<Row> {
        let p = &self.known[self.i];
        let found = p.entry?;
        let is_app = |a: usize| {
            let a = &self.known[a];
            let of_app = |f: Found| f.entry.id == found.entry.id && (f.exact || p.is_java());
            a.entry.is_some_and(of_app) && stem(a.program) != stem(p.program)
        };
        let can_be_app = self.window[self.i] || p.is_java();
        let let_go = !found.exact && can_be_app && self.walk.ancestors(self.i).any(is_app);
        (!let_go).then(|| entry_row(found.entry))
    }

    /// What was started in a terminal or an editor.
    pub fn own(&self) -> Row {
        let p = &self.known[self.i];
        own_row(&p.key(), p.title())
    }

    /// Rule 9, for `i`.
    pub fn own_program(&self, i: usize) -> Row {
        let p = &self.known[i];
        Row {
            key: p.key(),
            name: p.title().to_owned(),
            bundle_id: None,
            bundle_path: Some(PathBuf::from(p.path.unwrap_or(p.program))),
            own_row: false,
        }
    }
}

pub fn entry_row(entry: &DesktopEntry) -> Row {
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
