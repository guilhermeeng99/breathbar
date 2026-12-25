//! AC-6, AC-7 and the rows of AC-8 on Linux.

use std::path::Path;

use super::*;
use crate::processes::apps_linux::CUT;
use crate::processes::place::{Facts, SELF_KEY, file_name};

#[path = "classify_linux_tree_tests.rs"]
mod trees;
#[path = "classify_linux_unit_tests.rs"]
mod units;

const ME: i32 = 9000;
/// `systemd --user`, the parent of most programs.
const USER: i32 = 100;

fn slice(rest: &str) -> String {
    format!("/user.slice/user-1000.slice/user@1000.service/{rest}")
}

fn app_unit(unit: &str) -> String {
    slice(&format!("app.slice/{unit}"))
}

/// `program` is empty when `Exec` says nothing about the app.
fn entry(id: &str, program: &str) -> DesktopEntry {
    // The programs of entries that are scripts, in the usual packages.
    const SCRIPTS: [&str; 7] = [
        "blueman-manager",
        "discord",
        "firefox",
        "libreoffice",
        "lutris",
        "obsidian",
        "steam",
    ];
    DesktopEntry {
        id: id.into(),
        file: format!("/usr/share/applications/{id}.desktop").into(),
        name: format!("Name of {id}"),
        program: (!program.is_empty()).then(|| program.into()),
        script: SCRIPTS.contains(&file_name(program, '/')),
        bare: true,
        no_display: false,
        dev_host: false,
    }
}

/// The processes of one user, started in the order they are added.
struct Desk {
    procs: Vec<LinuxProc>,
    entries: Vec<DesktopEntry>,
    me: Me,
}

impl Desk {
    fn new() -> Self {
        let entries = [
            ("google-chrome", "/opt/google/chrome/google-chrome"),
            ("code", "/usr/share/code/code"),
            ("org.gnome.Terminal", "/usr/bin/gnome-terminal"),
            ("org.gnome.Nautilus", "/usr/bin/nautilus"),
            (
                "libreoffice-startcenter",
                "/usr/lib/libreoffice/program/soffice",
            ),
            (
                "jetbrains-toolbox",
                "/home/u/.local/share/JetBrains/Toolbox/bin/jetbrains-toolbox",
            ),
            ("steam", "/usr/games/steam"),
            ("net.lutris.Lutris", "/usr/games/lutris"),
            // Only known by its unit: a Flatpak, a Snap.
            ("org.mozilla.firefox", ""),
            ("firefox_firefox", ""),
            ("code_code", ""),
            ("com.visualstudio.code", ""),
        ];
        let mut desk = Self {
            procs: Vec::new(),
            entries: entries.map(|(id, program)| entry(id, program)).into(),
            me: Me {
                pid: ME,
                appimage: None,
            },
        };
        desk.add(USER, 1, "/usr/lib/systemd/systemd", &slice("init.scope"));
        desk
    }

    fn add(&mut self, pid: i32, ppid: i32, path: &str, cgroup: &str) -> &mut Self {
        let name: String = file_name(path, '/').chars().take(CUT).collect();
        self.procs.push(LinuxProc {
            facts: Facts {
                pid,
                ppid: Some(ppid),
                start: 1000 + self.procs.len() as u64,
                ours: true,
                window: false,
                name,
                path: Some(path.to_owned()),
            },
            cgroup: Some(cgroup.to_owned()),
            tty: 0,
        });
        self
    }

    fn last(&mut self) -> &mut Facts {
        &mut self.procs.last_mut().unwrap().facts
    }

    /// The last one has a window.
    fn window(&mut self) -> &mut Self {
        self.last().window = true;
        self
    }

    /// The system refuses the path of the last one.
    fn refused(&mut self) -> &mut Self {
        self.last().path = None;
        self
    }

    fn places(&self) -> HashMap<i32, Place> {
        let folders = Folders::new(Some("/home/u".into()));
        let apps = Apps::new(self.entries.clone(), &folders);
        places(&self.procs, &self.me, &folders, &apps)
    }

    fn row(&self, pid: i32) -> Row {
        match self.places().remove(&pid) {
            Some(Place::App(row)) => row,
            other => panic!("{pid}: {other:?}"),
        }
    }

    fn key(&self, pid: i32) -> String {
        self.row(pid).key
    }

    fn is_system(&self, pid: i32) -> bool {
        self.places()[&pid] == Place::System
    }
}

const CHROME: &str = "/opt/google/chrome/chrome";
const CODE: &str = "/usr/share/code/code";
const NODE: &str = "/usr/bin/node";
const TERMINAL: &str = "/usr/libexec/gnome-terminal-server";

/// GNOME Terminal 1 with bash 2 in a tab; gives the tab's unit.
fn with_terminal(desk: &mut Desk) -> String {
    let unit = app_unit("app-org.gnome.Terminal.slice");
    let tab = format!("{unit}/vte-spawn-0f7c8c4e-7a53-4d4e-9a54-5f8b1d1c2e3f.scope");
    desk.add(
        1,
        USER,
        TERMINAL,
        &format!("{unit}/gnome-terminal-server.service"),
    );
    desk.add(2, 1, "/usr/bin/bash", &tab);
    tab
}

#[test]
fn rule_1_not_ours() {
    let mut desk = Desk::new();
    desk.add(1, USER, CHROME, "/system.slice/x.service")
        .window();
    desk.last().ours = false;
    assert!(desk.is_system(1));
}

/// AC-8: without the process that serves our files we crash.
#[test]
fn rule_2_breathbar_and_its_appimage() {
    let unit = app_unit("app-gnome-Breathbar-9000.scope");
    let appimage = "/home/u/Applications/Breathbar_1.0.0_amd64.AppImage";
    let mut desk = Desk::new();
    desk.add(1, USER, appimage, &unit);
    desk.add(ME, 1, "/tmp/.mount_BreathAb12Cd/usr/bin/breathbar", &unit);
    desk.add(
        2,
        ME,
        "/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/WebKitWebProcess",
        &unit,
    );
    assert_eq!(desk.key(1), format!("exe:{appimage}"));
    desk.me.appimage = Some(appimage.into());
    let row = desk.row(ME);
    assert_eq!(
        (row.key.as_str(), row.name.as_str()),
        (SELF_KEY, "Breathbar")
    );
    assert!(row.bundle_path.is_some());
    assert_eq!(desk.key(1), SELF_KEY);
    assert_eq!(desk.key(2), SELF_KEY);
}

#[test]
fn rule_3_helpers() {
    let mut desk = Desk::new();
    let unit = app_unit("app-gnome-org.gnome.Nautilus-1.scope");
    desk.add(1, USER, "/usr/bin/nautilus", &unit).window();
    desk.add(2, 1, "/usr/bin/bwrap", &unit);
    desk.add(3, 2, "/usr/lib/webkit2gtk-4.1/WebKitNetworkProcess", &unit);
    // Its name is cut, and its path refused.
    desk.add(4, 2, "/usr/lib/webkit2gtk-4.1/WebKitWebProcess", &unit)
        .refused();
    assert_eq!(desk.last().name, "WebKitWebProces");
    // Nobody above: it stands for itself.
    desk.add(5, 9999, "/usr/bin/xdg-dbus-proxy", &slice("init.scope"));
    for pid in 2..5 {
        assert_eq!(desk.key(pid), "org.gnome.nautilus", "{pid}");
    }
    assert_eq!(desk.key(5), "exe:/usr/bin/xdg-dbus-proxy");
}

/// AC-6: they hold most of Chrome's memory, and the system refuses their path.
#[test]
fn renderers_without_a_path() {
    let renderers = |unit: &str, parent: i32, desk: &mut Desk| {
        desk.add(10, parent, CHROME, unit).window();
        desk.add(11, 10, "/opt/google/chrome/chrome_crashpad_handler", unit);
        desk.add(12, 10, CHROME, unit).refused();
        desk.add(13, 12, CHROME, unit).refused();
        for pid in 11..14 {
            assert_eq!(desk.row(pid), desk.row(10), "{unit} {pid}");
        }
        assert_eq!(desk.key(10), "google-chrome");
    };
    renderers(
        &app_unit(r"app-gnome-google\x2dchrome-10.scope"),
        USER,
        &mut Desk::new(),
    );
    renderers(
        "/user.slice/user-1000.slice/session-2.scope",
        USER,
        &mut Desk::new(),
    );
    // From a terminal, whose unit it then has.
    let mut desk = Desk::new();
    let tab = with_terminal(&mut desk);
    renderers(&tab, 2, &mut desk);

    // Of an editor, whose unit makes own rows.
    let unit = app_unit("app-gnome-code-20.scope");
    desk.add(20, USER, CODE, &unit).window();
    desk.add(21, 20, CODE, &unit).refused();
    desk.add(22, 21, CODE, &unit).refused();
    assert_eq!(
        (desk.key(20), desk.key(21), desk.key(22)),
        ("code".into(), "code".into(), "code".into())
    );
    // Its parent is gone, or is another app: the unit still says whose it is.
    let chrome = app_unit(r"app-gnome-google\x2dchrome-10.scope");
    desk.add(30, USER, CHROME, &chrome).refused();
    desk.add(31, 20, CHROME, &chrome).refused();
    assert_eq!(desk.key(30), "google-chrome");
    assert_eq!(desk.key(31), "google-chrome");
}

/// AC-8, and rule 4.
#[test]
fn rule_4_the_system() {
    let mut desk = Desk::new();
    let session = "/user.slice/user-1000.slice/session-2.scope";
    desk.add(1, 50, "/usr/libexec/gdm-wayland-session", session);
    desk.add(2, 1, "/usr/libexec/gnome-session-binary", session);
    desk.add(
        3,
        USER,
        "/usr/bin/gnome-shell",
        &slice("session.slice/org.gnome.Shell@wayland.service"),
    );
    desk.add(
        4,
        USER,
        "/usr/libexec/unlisted",
        &slice("session.slice/unlisted.service"),
    );
    // Listed by its process name: the file is Python's.
    desk.add(5, 1, "/usr/bin/python3.12", session).last().name = "qtile".into();
    // Not named, but it started one of them.
    desk.add(
        6,
        60,
        "/usr/bin/bash",
        "/user.slice/user-1000.slice/session-4.scope",
    );
    desk.add(
        7,
        6,
        "/usr/bin/sway",
        "/user.slice/user-1000.slice/session-4.scope",
    );
    for pid in 1..8 {
        assert!(desk.is_system(pid), "{pid}");
    }
    assert!(desk.is_system(USER));
    // What the session starts is not a part of it.
    desk.add(8, 7, CHROME, "/user.slice/user-1000.slice/session-4.scope")
        .window();
    desk.add(
        9,
        7,
        "/usr/bin/foot-like",
        "/user.slice/user-1000.slice/session-4.scope",
    );
    assert_eq!(desk.key(8), "google-chrome");
    assert_eq!(desk.key(9), "exe:/usr/bin/foot-like");
}

/// A second desktop in a window: the terminal it was started from is no session.
#[test]
fn a_nested_desktop_does_not_hide_the_terminal() {
    let mut desk = Desk::new();
    let tab = with_terminal(&mut desk);
    desk.add(3, 2, "/usr/bin/sway", &tab).window();
    assert_eq!(desk.key(1), "org.gnome.terminal");
    assert!(desk.row(2).own_row);
    assert!(desk.is_system(3));
}

/// Ubuntu starts Files from its dock through the session bus.
#[test]
fn apps_of_the_session_bus() {
    for unit in [
        "session.slice/dbus.service",
        "session.slice/dbus-broker.service",
    ] {
        let mut desk = Desk::new();
        desk.add(1, USER, "/usr/bin/nautilus", &slice(unit))
            .window();
        desk.add(2, USER, "/usr/libexec/unlisted", &slice(unit));
        assert_eq!(desk.key(1), "org.gnome.nautilus");
        assert!(desk.is_system(2), "no desktop entry");
    }
    let mut desk = Desk::new();
    desk.add(
        1,
        USER,
        "/usr/bin/nautilus",
        &slice("session.slice/other.service"),
    );
    assert!(desk.is_system(1));
}

#[test]
fn rule_5_the_install_folder() {
    let mut desk = Desk::new();
    let unit = app_unit("app-gnome-unknown-1.scope");
    desk.add(1, USER, "/opt/tool/bin/tool", &unit).window();
    desk.add(2, 1, "/opt/tool/lib/worker", &unit);
    desk.add(3, 2, "/opt/tool/bin/tool", &unit).window();
    desk.add(4, 1, "/opt/tool/bin/other", &unit).window();
    assert_eq!(desk.row(2), desk.row(1));
    assert_eq!(desk.row(3), desk.row(1), "the same program");
    assert_eq!(desk.key(4), "exe:/opt/tool/bin/other");
    // LibreOffice: the window belongs to the other half of the program.
    let program = "/usr/lib/libreoffice/program";
    let unit = app_unit("app-gnome-libreoffice\\x2dwriter-10.scope");
    desk.add(10, USER, &format!("{program}/oosplash"), &unit);
    desk.add(11, 10, &format!("{program}/soffice.bin"), &unit)
        .window();
    assert_eq!(desk.key(10), "libreoffice-startcenter");
    assert_eq!(desk.key(11), "libreoffice-startcenter");
}

#[test]
fn rule_6_the_program_of_an_entry() {
    let mut desk = Desk::new();
    // No unit at all, as on Xfce.
    let session = "/user.slice/user-1000.slice/session-2.scope";
    desk.add(1, USER, CHROME, session).window();
    desk.add(2, USER, "/usr/bin/nautilus", session).window();
    let row = desk.row(1);
    assert_eq!(row.key, "google-chrome");
    assert_eq!(row.name, "Name of google-chrome");
    assert_eq!(row.bundle_id.as_deref(), Some("google-chrome"));
    assert_eq!(
        row.bundle_path.as_deref(),
        Some(Path::new("/usr/share/applications/google-chrome.desktop"))
    );
    let row = desk.row(2);
    assert_eq!(
        (row.key.as_str(), row.bundle_id.as_deref()),
        ("org.gnome.nautilus", Some("org.gnome.Nautilus"))
    );
}

/// AC-7: quit asks windows only in a row with a `bundle_path`.
#[test]
fn every_row_but_own_rows_has_a_bundle_path() {
    let mut desk = Desk::new();
    let tab = with_terminal(&mut desk);
    desk.add(3, 2, NODE, &tab);
    desk.add(4, 2, "/tmp/.mount_ObsidiAb12Cd/obsidian", &tab);
    desk.add(5, 9999, "/x/secret", "/session-2.scope").refused();
    desk.add(ME, USER, "/usr/bin/breathbar", "/session-2.scope")
        .refused();
    for (pid, place) in desk.places() {
        if let Place::App(row) = place {
            assert_eq!(row.bundle_path.is_none(), row.own_row, "{pid}: {row:?}");
            assert_eq!(row.key.starts_with("own:"), row.own_row, "{pid}: {row:?}");
        }
    }
    assert_eq!(desk.key(4), "own:name:obsidian");
}

#[test]
fn a_cycle_of_parents_ends() {
    let mut desk = Desk::new();
    desk.add(1, 2, NODE, "/a");
    desk.add(2, 1, NODE, "/a").refused();
    for p in &mut desk.procs {
        p.facts.start = 5;
    }
    assert_eq!(desk.places().len(), 3);
}
