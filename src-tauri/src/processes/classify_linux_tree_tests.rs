//! AC-6 with the processes of real desktops: which rows there are, and what the
//! button of each one does. A program in the wrong row would be ended with it.

use std::collections::{BTreeSet, HashSet};
use std::time::Instant;

use super::*;
use crate::processes::aggregate::{Footprint, RawProc, Responsible};
use crate::processes::assemble::{Reading, snapshot};
use crate::processes::known_linux::shown_names;
use crate::quit::plan::{Target, graceful, predicts_gui, shown};

#[path = "classify_linux_game_tests.rs"]
mod games;
#[path = "classify_linux_opened_tests.rs"]
mod opened;
#[path = "classify_linux_together_tests.rs"]
mod together;

const HASH: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90";
const PYTHON: &str = "/usr/bin/python3.12";
/// The one unit of a login on a desktop that makes none for its apps.
const SESSION: &str = "/user.slice/user-1000.slice/session-2.scope";

/// A desktop with Breathbar and these entries.
fn desk(entries: &[(&str, &str)]) -> Desk {
    let mut desk = Desk::new();
    let entries = entries.iter().map(|(id, program)| entry(id, program));
    desk.entries = entries.collect();
    desk.add(ME, USER, "/usr/bin/breathbar", SESSION);
    desk
}

impl Desk {
    /// The last one has this name, as a script or a program in Wine has.
    fn named(&mut self, name: &str) -> &mut Self {
        self.last().name = cut_name(name);
        self
    }

    /// The last one runs in this terminal.
    fn tty(&mut self, number: i32) -> &mut Self {
        self.procs.last_mut().unwrap().tty = number;
        self
    }

    /// `<key>: <pids>`, with what a click on "Quit" does with them. Without the
    /// system and Breathbar.
    fn rows(&self) -> BTreeSet<String> {
        let raw = |p: &LinuxProc| RawProc {
            pid: p.facts.pid,
            start: p.facts.start,
            ppid: p.facts.ppid,
            path: p.facts.path.as_ref().map(PathBuf::from),
            responsible: Responsible::Unsupported,
            footprint: Footprint::Read(1 << 20),
            cpu_raw: 0.0,
            name: p.facts.name.clone(),
        };
        let windows = self.procs.iter().filter(|p| p.facts.window);
        let windows: HashSet<i32> = windows.map(|p| p.facts.pid).collect();
        let read = Reading {
            started: Instant::now(),
            procs: self.procs.iter().map(raw).collect(),
            places: self.places(),
            windows: windows.clone(),
            names: shown_names(&self.procs),
        };
        let text = |pids: &[i32]| -> String {
            let pids: Vec<String> = pids.iter().map(ToString::to_string).collect();
            pids.join(" ")
        };
        let apps = snapshot(read, 1 << 30, 1).apps.into_iter();
        apps.filter(|app| app.key != SELF_KEY)
            .map(|app| {
                let targets: Vec<Target> = app.processes.iter().map(Target::from).collect();
                let gui = app.pids.iter().filter(|pid| windows.contains(pid));
                let gui: HashSet<i32> = gui.filter(|_| !app.own_row).copied().collect();
                let told = shown(app.own_row, &app.processes);
                let told: HashSet<i32> = told.iter().map(|p| p.pid).collect();
                let asks = predicts_gui(app.own_row, &app.processes);
                let mut ended = graceful(&targets, &gui, &told, asks).sigterm;
                ended.sort_unstable();
                // Whoever is ended was listed, and with its window nobody is.
                assert!(ended.iter().all(|pid| told.contains(pid)), "{}", app.key);
                let mut asked: Vec<i32> = gui.into_iter().collect();
                asked.sort_unstable();
                match asked.is_empty() {
                    true => format!("{}: ends {}", app.key, text(&ended)),
                    false => {
                        assert!(ended.is_empty(), "{}", app.key);
                        let all = text(&app.pids);
                        format!("{}: {all}, asks {}", app.key, text(&asked))
                    }
                }
            })
            .collect()
    }

    /// Exactly these rows. When no window is known, as on Wayland, the same
    /// processes are in the same rows: they are listed and ended.
    #[track_caller]
    fn check(&mut self, rows: &[&str]) {
        let want: BTreeSet<String> = rows.iter().map(|row| (*row).to_owned()).collect();
        assert_eq!(self.rows(), want);
        for p in &mut self.procs {
            p.facts.window = false;
        }
        let ended = want.iter().map(|row| match row.split_once(", asks") {
            Some((row, _)) => row.replacen(": ", ": ends ", 1),
            None => row.clone(),
        });
        assert_eq!(self.rows(), ended.collect(), "without windows");
    }
}

fn cut_name(name: &str) -> String {
    crate::processes::apps_linux::cut(name).to_owned()
}

fn gnome(id: &str, pid: i32) -> String {
    app_unit(&format!("app-gnome-{id}-{pid}.scope"))
}

fn kde(id: &str) -> String {
    app_unit(&format!("app-{id}@{HASH}.service"))
}

#[test]
fn gnome_desktop() {
    let mut desk = desk(&[
        ("google-chrome", "/opt/google/chrome/google-chrome"),
        ("org.gnome.Nautilus", "/usr/bin/nautilus"),
        ("org.gnome.Terminal", "/usr/bin/gnome-terminal"),
        ("org.gnome.Weather", "/usr/bin/gnome-weather"),
        ("slack", "/usr/lib/slack/slack"),
    ]);
    desk.entries[3].script = true;
    let shell = slice("session.slice/org.gnome.Shell@wayland.service");
    desk.add(3, USER, "/usr/bin/gnome-shell", &shell);
    let tab = with_terminal(&mut desk);
    desk.add(4, 2, NODE, &tab);
    let chrome = gnome(r"google\x2dchrome", 10);
    desk.add(10, USER, CHROME, &chrome).window();
    desk.add(11, 10, CHROME, &chrome).refused();
    desk.add(12, 11, CHROME, &chrome).refused();
    // Its parent has ended.
    let handler = "/opt/google/chrome/chrome_crashpad_handler";
    desk.add(13, USER, handler, &chrome);
    let slack = gnome("slack", 20);
    desk.add(20, USER, "/usr/lib/slack/slack", &slack).window();
    desk.add(21, 20, "/usr/lib/slack/slack", &slack).refused();
    // Files, and the program in a sandbox that draws its previews.
    let files = app_unit("dbus-:1.2-org.gnome.Nautilus@0.service");
    desk.add(30, USER, "/usr/bin/nautilus", &files).window();
    desk.add(31, 30, "/usr/bin/bwrap", &files);
    desk.add(
        32,
        31,
        "/usr/libexec/glycin-loaders/2+/glycin-image-rs",
        &files,
    );
    // An app in JavaScript.
    let weather = gnome("org.gnome.Weather", 40);
    desk.add(40, USER, "/usr/bin/gjs-console", &weather)
        .named("gnome-weather")
        .window();
    desk.check(&[
        "google-chrome: 10 11 12 13, asks 10",
        "org.gnome.nautilus: 30 31 32, asks 30",
        "org.gnome.terminal: ends 1",
        "org.gnome.weather: 40, asks 40",
        "own:exe:/usr/bin/bash: ends 2",
        "own:exe:/usr/bin/node: ends 4",
        "slack: 20 21, asks 20",
    ]);
}

/// The services of KDE lie side by side, some of them with an entry.
#[test]
fn kde_desktop() {
    let libexec = "/usr/lib/x86_64-linux-gnu/libexec";
    let portal = format!("{libexec}/xdg-desktop-portal-kde");
    let notifier = format!("{libexec}/DiscoverNotifier");
    let mut desk = desk(&[
        ("org.freedesktop.impl.portal.desktop.kde", &portal),
        ("org.kde.discover.notifier", &notifier),
        ("org.kde.dolphin", "/usr/bin/dolphin"),
        ("org.kde.konsole", "/usr/bin/konsole"),
        ("firefox", "/usr/bin/firefox"),
    ]);
    let dolphin = kde("org.kde.dolphin");
    let worker = format!("{libexec}/kf6/kioworker");
    desk.add(10, USER, "/usr/bin/dolphin", &dolphin).window();
    desk.add(11, 10, &worker, &dolphin);
    let baloo = slice("background.slice/kde-baloo.service");
    desk.add(12, USER, &format!("{libexec}/kf6/baloo_file"), &baloo);
    desk.add(13, USER, &notifier, &kde("org.kde.discover.notifier"));
    let firefox = kde("firefox");
    let program = "/usr/lib/firefox/firefox";
    desk.add(20, USER, program, &firefox).window();
    desk.add(21, 20, program, &firefox).named("Isolated Web Co");
    let konsole = app_unit(&format!("app-org.kde.konsole-{HASH}.scope"));
    let main = format!("{konsole}/main.scope");
    let tab = format!("{konsole}/tab(31).scope");
    desk.add(30, USER, "/usr/bin/konsole", &main).window();
    desk.add(31, 30, "/usr/bin/bash", &tab);
    desk.add(32, 31, "/usr/bin/vim", &tab);
    desk.check(&[
        &format!("exe:{libexec}/kf6/baloo_file: ends 12"),
        "firefox: 20 21, asks 20",
        "org.kde.discover.notifier: ends 13",
        "org.kde.dolphin: 10 11, asks 10",
        "org.kde.konsole: 30, asks 30",
        "own:exe:/usr/bin/bash: ends 31",
        "own:exe:/usr/bin/vim: ends 32",
    ]);
}

/// Sway, i3, Xfce, Mint. Programs in Python have only the name of their script.
#[test]
fn a_desktop_without_units() {
    let mut desk = desk(&[
        ("blueman-manager", "/usr/bin/blueman-manager"),
        ("foot", "/usr/bin/foot"),
        ("net.lutris.Lutris", "/usr/games/lutris"),
        ("slack", "/usr/lib/slack/slack"),
    ]);
    desk.add(5, 50, "/usr/bin/sway", SESSION);
    desk.add(10, 5, "/usr/lib/slack/slack", SESSION).window();
    desk.add(11, 10, "/usr/lib/slack/slack", SESSION).refused();
    let scripts = ["blueman-applet", "mintupdate", "blueman-manager", "lutris"];
    for (pid, script) in (20..).zip(scripts) {
        desk.add(pid, 5, PYTHON, SESSION).named(script);
    }
    desk.add(30, 5, "/usr/bin/foot", SESSION).window();
    desk.add(31, 30, "/usr/bin/bash", SESSION);
    desk.add(32, 31, "/usr/bin/vim", SESSION);
    desk.check(&[
        "blueman-manager: ends 22",
        "foot: 30, asks 30",
        "name:blueman-applet: ends 20",
        "name:mintupdate: ends 21",
        "net.lutris.lutris: ends 23",
        "own:exe:/usr/bin/bash: ends 31",
        "own:exe:/usr/bin/vim: ends 32",
        "slack: 10 11, asks 10",
    ]);
    assert_eq!(desk.row(20).name, "blueman-applet");
}

/// The unit of a terminal lives on as long as something runs in it, and the
/// next one that is opened has the same key.
#[test]
fn a_closed_terminal_with_tmux_left() {
    let konsole = |hash: &str, below| {
        let unit = app_unit(&format!("app-org.kde.konsole-{hash}.scope"));
        format!("{unit}/{below}")
    };
    let old = HASH.replace('a', "b");
    for (id, program, before, now) in [
        (
            "Alacritty",
            "/usr/bin/alacritty",
            gnome("Alacritty", 9),
            gnome("Alacritty", 20),
        ),
        (
            "org.kde.konsole",
            "/usr/bin/konsole",
            konsole(&old, "tab(8).scope"),
            konsole(HASH, "main.scope"),
        ),
        // Not in the list, and its entry says nothing either.
        (
            "org.new.Term",
            "/usr/bin/new-term",
            gnome("org.new.Term", 9),
            gnome("org.new.Term", 20),
        ),
    ] {
        let mut desk = desk(&[(id, program)]);
        desk.add(10, USER, "/usr/bin/tmux", &before);
        desk.add(11, 10, "/usr/bin/bash", &before);
        desk.add(12, 11, "/usr/bin/vim", &before);
        desk.add(20, USER, program, &now).window();
        let own = if id == "org.new.Term" { "" } else { "own:" };
        desk.check(&[
            &format!("{}: 20, asks 20", id.to_lowercase()),
            &format!("{own}exe:/usr/bin/bash: ends 11"),
            &format!("{own}exe:/usr/bin/tmux: ends 10"),
            &format!("{own}exe:/usr/bin/vim: ends 12"),
        ]);
    }
}

/// The default terminal of Pop!_OS, and one that only its categories give away.
#[test]
fn other_terminals() {
    for (id, listed) in [("com.system76.CosmicTerm", true), ("org.new.Term", false)] {
        let mut desk = desk(&[(id, "/usr/bin/cosmic-term")]);
        desk.entries[0].dev_host = !listed;
        let unit = app_unit(&format!("app-cosmic-{id}-10.scope"));
        desk.add(10, USER, "/usr/bin/cosmic-term", &unit).window();
        desk.add(11, 10, "/usr/bin/bash", &unit);
        desk.add(12, 11, NODE, &unit);
        desk.add(13, 11, "/usr/bin/vim", &unit);
        // A program that hides its path is not the shell that started it.
        desk.add(14, 11, "/usr/bin/keepassxc", &unit).refused();
        // The window of the terminal itself is a web page.
        let page = "/usr/lib/qt6/libexec/QtWebEngineProcess";
        desk.add(15, 10, page, &unit).refused();
        desk.check(&[
            &format!("{}: 10 15, asks 10", id.to_lowercase()),
            "own:exe:/usr/bin/bash: ends 11",
            "own:exe:/usr/bin/node: ends 12",
            "own:exe:/usr/bin/vim: ends 13",
            "own:name:keepassxc: ends 14",
        ]);
    }
}

/// The first user of a computer has the number that many images use.
#[test]
fn containers_are_not_the_persons_programs() {
    let mut desk = desk(&[("node-app", "/usr/local/bin/node-app")]);
    let id = |digit: &str| digit.repeat(64);
    let units = [
        format!("/system.slice/docker-{}.scope", id("a")),
        format!("/system.slice/docker-{}.scope", id("b")),
        slice(&format!("user.slice/libpod-{}.scope/container", id("c"))),
        // A service of the computer that runs as this user.
        "/system.slice/backup.service".to_owned(),
    ];
    for (pid, unit) in (10..).zip(&units) {
        desk.add(pid, USER, "/usr/local/bin/node", unit);
    }
    desk.add(20, USER, "/usr/local/bin/node-app", &units[0]);
    desk.add(21, USER, "/usr/local/bin/node", SESSION);
    desk.check(&["exe:/usr/local/bin/node: ends 21"]);
    // Without systemd nobody has a slice, and only containers are told apart.
    let breathbar = desk.procs.iter_mut().find(|p| p.facts.pid == ME);
    breathbar.unwrap().cgroup = Some("/".to_owned());
    desk.check(&[
        "exe:13:/usr/local/bin/node: ends 13",
        "exe:21:/usr/local/bin/node: ends 21",
    ]);
}

#[test]
fn two_python_programs() {
    let mut desk = desk(&[]);
    // Their scripts have names, and the process list shows them.
    desk.add(10, USER, PYTHON, SESSION).named("blueman-applet");
    desk.add(11, USER, PYTHON, SESSION).named("ulauncher");
    // `python3 server.py` twice, one of them with a child.
    desk.add(20, USER, PYTHON, SESSION).named("python3");
    desk.add(21, 20, PYTHON, SESSION).named("python3");
    desk.add(22, USER, PYTHON, SESSION).named("python3");
    desk.check(&[
        "name:blueman-applet: ends 10",
        "name:ulauncher: ends 11",
        "exe:20:/usr/bin/python3.12: ends 20 21",
        "exe:22:/usr/bin/python3.12: ends 22",
    ]);
    assert_eq!(shown_names(&desk.procs)[&10], "blueman-applet");
    // Java is everybody's, although one program beside it has an entry.
    let java = "/usr/lib/jvm/java-21/bin";
    desk.entries
        .push(entry("jconsole", &format!("{java}/jconsole")));
    desk.add(30, USER, &format!("{java}/java"), SESSION);
    assert_eq!(desk.key(30), format!("exe:{java}/java"));
    assert_eq!(desk.row(21).name, "python3.12 (20)");
}

/// Arch has one Electron for all apps that need it.
#[test]
fn two_apps_on_one_electron() {
    let entries = [("obsidian", "/usr/bin/obsidian"), ("element", "")];
    let electron = "/usr/lib/electron33/electron";
    let mut with_units = desk(&entries);
    for (pid, id) in [(10, "obsidian"), (20, "element")] {
        let unit = gnome(id, pid);
        with_units.add(pid, USER, electron, &unit).window();
        with_units.add(pid + 1, pid, electron, &unit).refused();
    }
    with_units.check(&["obsidian: 10 11, asks 10", "element: 20 21, asks 20"]);
    // Without units nothing says which app it is, but each has its own row.
    let mut without = desk(&entries);
    for pid in [10, 20] {
        without.add(pid, USER, electron, SESSION).window();
        without.add(pid + 1, pid, electron, SESSION).refused();
    }
    without.check(&[
        &format!("exe:10:{electron}: 10 11, asks 10"),
        &format!("exe:20:{electron}: 20 21, asks 20"),
    ]);
    assert_eq!(without.row(11).name, "electron (10)");
}
