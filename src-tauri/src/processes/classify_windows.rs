//! PURE: which row a process of Windows goes to (SPEC-0032 §3.5).

use std::collections::HashMap;
use std::path::PathBuf;

use super::aggregate::Row;
use super::hosts_windows::is_host_program;
use super::install_windows::{Folders, is_unix_tool};
use super::place::{Facts, Place, Program, Walk, file_name, own_row, self_row, stem};
use super::runtime::{is_shared_runtime, split};
use super::system_names_windows::{EXPLORER, is_system};

const SEP: char = '\\';

/// Programs that work for the one that started them (rule 3), in lower case.
const HELPERS: [&str; 4] = [
    "msedgewebview2",
    "conhost",
    "crashpad_handler",
    "steamwebhelper",
];

/// One process with what only Windows knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowsProc {
    pub facts: Facts,
    /// `GetApplicationUserModelId`, for the name and the icon of a store app.
    pub app_id: Option<String>,
}

/// The place of each process by pid. `names` gives the name of a program's row.
pub fn places(
    procs: &[WindowsProc],
    self_pid: i32,
    folders: &Folders,
    names: &mut dyn FnMut(&WindowsProc) -> String,
) -> HashMap<i32, Place> {
    let mut walk = Walk::new(procs.iter().map(|p| &p.facts));
    let known: Vec<Known> = procs.iter().map(Known::new).collect();
    let helper: Vec<bool> = known
        .iter()
        .map(|k| HELPERS.contains(&k.program()))
        .collect();
    let host = walk.hosts(&helper);
    let mut window: Vec<bool> = procs.iter().map(|p| p.facts.window).collect();
    walk.lend_windows(&mut window, &host);
    walk.lend_to_first_copy(&mut window, |i| known[i].program());
    for i in walk.order() {
        let case = Case {
            i,
            walk: &walk,
            known: &known,
            host: host[i],
            window: window[i],
            folders,
        };
        let place = case.place(self_pid, names);
        walk.set(i, place);
    }
    split(&mut walk, |i| {
        let runtime = is_shared_runtime(known[i].program());
        runtime.then(|| known[i].key(folders))
    });
    walk.finish()
}

/// Windows does not tell upper from lower case in paths, so every rule compares
/// lower case.
struct Known<'a> {
    proc: &'a WindowsProc,
    path: Option<String>,
    /// The file name, else the name of the process.
    file: String,
}

impl<'a> Known<'a> {
    fn new(proc: &'a WindowsProc) -> Self {
        let path = proc.facts.path.as_deref().map(str::to_lowercase);
        let file = match &path {
            Some(path) => file_name(path, SEP).to_owned(),
            None => proc.facts.name.to_lowercase(),
        };
        Self { proc, path, file }
    }

    /// Without `.exe`.
    fn program(&self) -> &str {
        self.file.strip_suffix(".exe").unwrap_or(&self.file)
    }

    /// Rule 9.
    fn key(&self, folders: &Folders) -> String {
        match &self.path {
            Some(path) => format!("exe:{}", folders.stable(path)),
            None => format!("name:{}", self.file),
        }
    }
}

/// The process `i` while its place is looked for.
struct Case<'a> {
    i: usize,
    walk: &'a Walk,
    known: &'a [Known<'a>],
    /// The program that `i` helps, if it is a helper.
    host: Option<usize>,
    window: bool,
    folders: &'a Folders,
}

impl Case<'_> {
    /// The rules of §3.5, in their order; 6 and 7 are Linux's.
    fn place(&self, self_pid: i32, names: &mut dyn FnMut(&WindowsProc) -> String) -> Place {
        let p = &self.known[self.i];
        if !p.proc.facts.ours {
            return Place::System;
        }
        if p.proc.facts.pid == self_pid {
            return Place::App(self_row(p.proc.facts.path.as_ref().map(PathBuf::from)));
        }
        if let Some(place) = self.host.and_then(|host| self.walk.place(host)) {
            return place.clone();
        }
        let of_a_terminal = self.has_terminal_above();
        if self.is_system(of_a_terminal) {
            return Place::System;
        }
        if let Some(row) = self.same_folder() {
            return Place::App(row);
        }
        let key = p.key(self.folders);
        if of_a_terminal && !self.window && p.path.is_some() {
            return Place::App(own_row(&key, &shown_file_name(&p.proc.facts)));
        }
        Place::App(Row {
            key,
            name: names(p.proc),
            bundle_id: Some(p.file.clone()),
            bundle_path: Some(icon_source(p.proc)),
            own_row: false,
        })
    }

    /// Explorer ends the look: what a person opens from there is no program of
    /// the terminal that Explorer itself was started from.
    fn has_terminal_above(&self) -> bool {
        self.walk
            .ancestors(self.i)
            .map(|a| self.known[a].program())
            .take_while(|program| *program != EXPLORER)
            .any(is_host_program)
    }

    /// Rule 4.
    fn is_system(&self, of_a_terminal: bool) -> bool {
        let p = &self.known[self.i];
        let program = p.program();
        if program != EXPLORER && is_system(program) {
            return true;
        }
        let Some(path) = &p.path else { return false };
        let unseen = !self.window && !is_host_program(program) && !of_a_terminal;
        self.folders.in_system_apps(path) || (unseen && self.folders.in_windows(path))
    }

    /// Rule 5. Not for the tools that Git or MSYS2 has in one folder: the editor
    /// in a shell is no part of the shell. A second `bash` is.
    fn same_folder(&self) -> Option<Row> {
        let me = &self.known[self.i];
        let starter = self.walk.ancestors(self.i).next();
        let again = starter.is_some_and(|a| self.known[a].program() == me.program());
        if !again && me.path.as_deref().is_some_and(is_unix_tool) {
            return None;
        }
        let program = |i: usize| {
            let p = &self.known[i];
            let stem = stem(&p.file);
            p.path.as_deref().map(|path| Program { path, stem })
        };
        self.walk
            .same_folder(self.i, self.window, SEP, program, |path| {
                self.folders.install_folder(path)
            })
    }
}

/// The file name as it is written, without `.exe`.
pub fn shown_file_name(facts: &Facts) -> String {
    let file = file_name(facts.path.as_deref().unwrap_or(&facts.name), SEP);
    let end = file.len().saturating_sub(".exe".len());
    match file.get(end..) {
        Some(ext) if end > 0 && ext.eq_ignore_ascii_case(".exe") => file[..end].to_owned(),
        _ => file.to_owned(),
    }
}

/// A store app has its name and icon in its package, the others in the program.
fn icon_source(p: &WindowsProc) -> PathBuf {
    match &p.app_id {
        Some(id) => PathBuf::from(format!(r"shell:AppsFolder\{id}")),
        None => PathBuf::from(p.facts.path.as_ref().unwrap_or(&p.facts.name)),
    }
}

/// A longer description is a sentence, not a name.
const MAX_NAME: usize = 64;

/// The first usable one of the package's and the program's name (§3.5).
pub fn row_name(package: Option<&str>, description: Option<&str>, facts: &Facts) -> String {
    let usable = |name: &&str| !name.is_empty() && name.chars().count() <= MAX_NAME;
    let mut names = [package, description].into_iter().flatten().map(str::trim);
    names
        .find(usable)
        .map_or_else(|| shown_file_name(facts), str::to_owned)
}

#[cfg(test)]
#[path = "classify_windows_tests.rs"]
mod tests;
