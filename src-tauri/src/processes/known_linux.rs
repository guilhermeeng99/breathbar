//! PURE: what one process of Linux says about itself, before anybody asks who
//! started it (SPEC-0032 §3.5).

use std::collections::HashMap;

use super::apps_linux::{Apps, CUT, Found, Unit, cut, is_of_snap};
use super::desktop_linux::DesktopEntry;
use super::install_linux::{
    Folders, game_folder, is_appimage, is_game_tool, is_mounted, program_key, snap_folder,
};
use super::place::{Facts, file_name, is_inside, stem};
use super::runtime::{is_shared_runtime, is_shell};
use super::system_names_linux::Called;
use super::units_linux::{Scope, in_terminal_tab, is_in, is_snap};

/// Programs that work for the one that started them (rule 3).
const HELPERS: [&str; 7] = [
    "WebKitWebProcess",
    "WebKitNetworkProcess",
    "WebKitGPUProcess",
    "QtWebEngineProcess",
    "bwrap",
    "xdg-dbus-proxy",
    "steamwebhelper",
];

/// What Wine starts beside every Windows program. No person started these.
const WINE_SERVICES: [&str; 13] = [
    "services.exe",
    "winedevice.exe",
    "plugplay.exe",
    "svchost.exe",
    "explorer.exe",
    "rpcss.exe",
    "tabtip.exe",
    "conhost.exe",
    "start.exe",
    "steam.exe",
    "wineboot.exe",
    "iexplore.exe",
    "xalia.exe",
];

/// One process with what only Linux knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinuxProc {
    pub facts: Facts,
    /// Its cgroup path, which holds the names of its units (§3.7).
    pub cgroup: Option<String>,
    /// The terminal that it runs in, 0 for none.
    pub tty: i32,
}

/// One process with what the desktop entries say about it.
pub struct Known<'a> {
    pub proc: &'a LinuxProc,
    /// This user's, and neither a service of the computer nor in a container.
    pub ours: bool,
    pub path: Option<&'a str>,
    /// The file name, else the name of the process.
    pub program: &'a str,
    pub entry: Option<Found<'a>>,
    pub unit: Option<(&'a DesktopEntry, Unit<'a>)>,
    /// A program of the Flatpak or Snap that its unit names, not a file that the
    /// person keeps.
    pub in_sandbox: bool,
    folders: &'a Folders,
}

impl<'a> Known<'a> {
    pub fn new(proc: &'a LinuxProc, scope: &Scope, folders: &'a Folders, apps: &'a Apps) -> Self {
        let path = proc.facts.path.as_deref();
        let cgroup = proc.cgroup.as_deref();
        let ours = proc.facts.ours && cgroup.is_none_or(|cgroup| scope.has(cgroup));
        let unit = ours.then(|| apps.by_unit(cgroup, path)).flatten();
        let in_flatpak = unit.is_some_and(|(_, unit)| unit.is_flatpak());
        let in_snap = |path: &str| {
            let is_snap = |unit| matches!(unit, Unit::Cgroup(unit) if is_snap(unit));
            let own = snap_folder(path).map(|folder| file_name(folder, '/'));
            unit.is_some_and(|(entry, unit)| {
                own.is_some_and(|own| is_snap(unit) || is_of_snap(&entry.id, own))
            })
        };
        let in_sandbox =
            path.is_some_and(|path| (in_flatpak || in_snap(path)) && !folders.is_personal(path));
        let mut known = Self {
            proc,
            ours,
            path,
            program: path.map_or(&proc.facts.name, |path| file_name(path, '/')),
            entry: None,
            unit,
            in_sandbox,
            folders,
        };
        // A path in a Flatpak is one of its own, whatever has it outside.
        if ours && !in_flatpak {
            known.entry = known.entry(apps).filter(|found| !known.is_game_of(found));
        }
        known
    }

    fn entry(&self, apps: &'a Apps) -> Option<Found<'a>> {
        let Some(path) = self.path else {
            return apps.by_name(&self.proc.facts.name);
        };
        if !self.runs_others() {
            return apps.by_program(path, self.folders);
        }
        // In a terminal `start.sh` is a file of the person, not that of a game.
        let known = |found: &Found| {
            let program = found.entry.program.as_deref().and_then(|p| p.to_str());
            self.proc.tty == 0 || program.is_some_and(|path| self.folders.is_installed(path))
        };
        let script = apps.by_script_name(&self.proc.facts.name);
        script.filter(known).or_else(|| {
            // The runtime that an app brings along, but not the Java beside
            // `jconsole`: that one is everybody's.
            let found = apps.by_program(path, self.folders)?;
            let program = found.entry.program.as_deref()?;
            let beside = program.parent()?.to_str()? == path.rsplit_once('/')?.0;
            (found.entry.script || !beside).then_some(found)
        })
    }

    /// A Steam game, or a tool that runs one, found by the name of a folder around
    /// it: it lies in Steam's, but the entry is that of another program.
    fn is_game_of(&self, found: &Found) -> bool {
        let program = found.entry.program.as_deref().and_then(|p| p.to_str());
        let game = self.path.and_then(game_folder);
        game.is_some_and(|game| !program.is_some_and(|path| is_inside(path, game, '/')))
    }

    /// Its file, or its process: a Python program has only its own process name.
    pub fn is_named(&self, matches: fn(&Called) -> bool) -> bool {
        matches(&Called {
            file: self.path.map(|path| file_name(path, '/')),
            process: &self.proc.facts.name,
        })
    }

    pub fn is_named_helper(&self) -> bool {
        let named = |h: &str| self.program == h || (h.len() > CUT && self.program == cut(h));
        HELPERS.into_iter().any(named)
    }

    pub fn is_shell(&self) -> bool {
        self.path.is_some() && is_shell(self.program)
    }

    /// It is a program for running other people's programs.
    pub fn is_runtime(&self) -> bool {
        self.path.is_some_and(is_runtime)
    }

    pub fn runs_others(&self) -> bool {
        self.is_shell() || self.is_runtime()
    }

    pub fn runs(&self) -> Option<&'a str> {
        runs(self.proc)
    }

    /// The name that tells a person what this is.
    pub fn title(&self) -> &'a str {
        self.runs().unwrap_or(self.program)
    }

    /// Rule 9.
    pub fn key(&self) -> String {
        match (self.runs(), self.path) {
            (None, Some(path)) => program_key(path),
            _ => format!("name:{}", self.title()),
        }
    }

    pub fn is_in(&self, unit: Unit) -> bool {
        match unit {
            Unit::Cgroup(unit) => self.proc.cgroup.as_deref().is_some_and(|c| is_in(c, unit)),
            Unit::Snap(folder) => self.path.is_some_and(|p| is_inside(p, folder, '/')),
        }
    }

    pub fn in_tab(&self) -> bool {
        self.proc.cgroup.as_deref().is_some_and(in_terminal_tab)
    }

    /// Its unit names the same app as that of `other`, or it has none.
    pub fn in_unit_of(&self, other: &Self) -> bool {
        let id = |known: &Self| known.unit.map(|(entry, _)| &entry.id);
        self.unit.is_none() || id(self) == id(other)
    }

    /// It lies in the snap of `entry`.
    pub fn in_snap_of(&self, entry: &DesktopEntry) -> bool {
        let folder = self.path.and_then(snap_folder);
        folder.is_some_and(|folder| is_of_snap(&entry.id, file_name(folder, '/')))
    }

    /// The names of the process and of the app are the same but for some words:
    /// `gnome-terminal-server` and `org.gnome.Terminal`, `chrome` and
    /// `google-chrome`. Alone this proves nothing.
    pub fn is_named_like(&self, entry: &DesktopEntry) -> bool {
        let own = (!self.runs_others())
            .then_some(self.program)
            .or(self.runs());
        own.is_some_and(|name| is_like(stem(name), entry))
    }

    /// It has the name of the program of `entry`, or the last one of its id.
    pub fn is_called(&self, entry: &DesktopEntry) -> bool {
        let own = (!self.runs_others())
            .then_some(self.program)
            .or(self.runs());
        let id = entry.id.rsplit(['.', '_']).next();
        let mut names = program_stem(entry).into_iter().chain(id);
        own.is_some_and(|own| names.any(|name| name.eq_ignore_ascii_case(stem(own))))
    }

    /// The same program, which may hide its path from others.
    pub fn is_copy_of(&self, other: &Self) -> bool {
        match self.path {
            Some(_) => self.path == other.path,
            None => self.program == cut(other.program),
        }
    }

    /// The same for the folder of its maker: `/usr/lib/gimp/2.0/plug-ins/…`.
    pub fn is_made_like(&self, entry: &DesktopEntry) -> bool {
        let maker = self.path.and_then(|path| self.folders.maker(path));
        maker.is_some_and(|name| is_like(name, entry))
    }

    /// The folder of its Steam game.
    pub fn game(&self) -> Option<&'a str> {
        self.path
            .and_then(game_folder)
            .filter(|folder| !is_game_tool(folder))
    }

    /// The file of an AppImage. The process serves the files of the app that runs
    /// from it.
    pub fn is_appimage(&self) -> bool {
        self.path.is_some_and(is_appimage)
    }

    pub fn is_mounted(&self) -> bool {
        self.path.is_some_and(is_mounted)
    }

    /// It only makes the container of Steam's Linux runtime around a program: a
    /// game, or the one that shows Steam's own windows.
    pub fn is_container_tool(&self) -> bool {
        let tools = ["srt-bwrap", "pv-bwrap", "pv-adverb"];
        tools.contains(&self.program) || self.program.starts_with("pressure-vessel-")
    }

    /// Steam starts each game below this one.
    pub fn is_reaper(&self) -> bool {
        self.program == "reaper"
    }

    pub fn is_wine(&self) -> bool {
        self.path.is_some_and(|path| {
            file_name(path, '/').starts_with("wine") || is_exe(&self.proc.facts.name)
        })
    }

    pub fn is_wine_service(&self) -> bool {
        let name = self.proc.facts.name.to_lowercase();
        self.is_wine() && (WINE_SERVICES.contains(&name.as_str()) || self.runs().is_none())
    }

    /// Java runs whole programs of other makers, also from the folder of an app:
    /// Prism Launcher brings the Java that Minecraft runs in.
    pub fn is_java(&self) -> bool {
        self.path.is_some() && self.program == "java"
    }
}

/// Like the program of the entry, or like the last part of its id.
fn is_like(name: &str, entry: &DesktopEntry) -> bool {
    let id = entry.id.rsplit('.').next();
    let mut names = program_stem(entry).into_iter().chain(id);
    names.any(|of| alike(name, of))
}

fn program_stem(entry: &DesktopEntry) -> Option<&str> {
    let program = entry.program.as_deref()?.to_str()?;
    Some(stem(file_name(program, '/')))
}

fn is_exe(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".exe")
}

/// One name has all words of the other, side by side.
fn alike(a: &str, b: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        let words = text.split(|c: char| !c.is_alphanumeric());
        let words = words.filter(|word| !word.is_empty());
        words.map(str::to_lowercase).collect()
    };
    let (a, b) = (words(a), words(b));
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    !short.is_empty() && long.windows(short.len()).any(|part| part == short)
}

fn is_runtime(path: &str) -> bool {
    is_shared_runtime(&file_name(path, '/').to_lowercase())
}

/// What runs in a runtime or a shell. A script has the name of its file as the
/// name of the process, a Windows program in Wine its own.
fn runs(p: &LinuxProc) -> Option<&str> {
    // Node calls its first thread so.
    const THREADS: [&str; 3] = ["MainThread", "node-MainThread", ""];
    let path = p.facts.path.as_deref()?;
    let program = file_name(path, '/');
    let name = p.facts.name.as_str();
    let is_other = is_exe(name) || !(is_shell(name) || is_runtime(name));
    let says = is_other && name != cut(program) && !THREADS.contains(&name);
    (says && (is_shell(program) || is_runtime(path))).then_some(name)
}

/// The names that the process list shows instead of `python3.12`.
pub fn shown_names(procs: &[LinuxProc]) -> HashMap<i32, String> {
    let named = |p| runs(p).map(|name| (p.facts.pid, name.to_owned()));
    procs.iter().filter_map(named).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc_(path: &str, name: &str) -> LinuxProc {
        LinuxProc {
            facts: Facts {
                pid: 1,
                ppid: None,
                start: 1,
                ours: true,
                window: false,
                name: name.into(),
                path: (!path.is_empty()).then(|| path.into()),
            },
            cgroup: None,
            tty: 0,
        }
    }

    #[test]
    fn what_runs_in_a_runtime() {
        for (path, name, runs) in [
            (
                "/usr/bin/python3.12",
                "blueman-applet",
                Some("blueman-applet"),
            ),
            ("/usr/bin/python3.12", "python3", None),
            ("/usr/bin/python3.12", "python3.12", None),
            ("/usr/bin/bash", "backup.sh", Some("backup.sh")),
            ("/usr/bin/bash", "bash", None),
            ("/usr/bin/dash", "sh", None),
            ("/usr/bin/node", "node-MainThread", None),
            ("/usr/lib/electron33/electron", "electron", None),
            ("/x/bin/wine64-preloader", "Hades.exe", Some("Hades.exe")),
            ("/x/bin/wine64-preloader", "wine64-preloade", None),
            // It has a name of its own.
            ("/usr/bin/mpv", "a thread", None),
            ("", "python3", None),
        ] {
            let p = proc_(path, name);
            let shown = shown_names(std::slice::from_ref(&p));
            assert_eq!(shown.get(&1).map(String::as_str), runs, "{path} {name}");
        }
    }

    #[test]
    fn names_that_are_alike() {
        for (a, b) in [
            ("gnome-terminal-server", "Terminal"),
            ("chrome", "google-chrome"),
            ("DesktopEditors", "onlyoffice-desktopeditors"),
            ("PrismLauncher", "prismlauncher"),
        ] {
            assert!(alike(a, b) && alike(b, a), "{a} {b}");
        }
        for (a, b) in [
            ("firefox", "slack"),
            ("tmux", "Alacritty"),
            ("dolphinx", "dolphin"),
            ("google-x-chrome", "google-chrome"),
            ("", "slack"),
            ("-", "-"),
        ] {
            assert!(!alike(a, b), "{a} {b}");
        }
    }
}
