//! AC-6 on Linux: rules 7 to 9, terminals and editors, and programs that are
//! not a part of the one that started them.

use super::*;

#[test]
fn rule_8_the_unit() {
    let mut desk = Desk::new();
    let flatpak = app_unit("app-flatpak-org.mozilla.firefox-1.scope");
    desk.add(1, USER, "/usr/bin/bwrap", &flatpak);
    desk.add(2, 1, "/app/lib/firefox/firefox", &flatpak);
    desk.add(3, 2, "/usr/bin/some-helper", &flatpak);
    for pid in 1..4 {
        assert_eq!(desk.key(pid), "org.mozilla.firefox", "{pid}");
    }
    // The same around an editor: no row for `bwrap` itself. The second one is the
    // first process of the sandbox, which takes all with it.
    let code = app_unit("app-flatpak-com.visualstudio.code-5.scope");
    desk.add(5, USER, "/usr/bin/bwrap", &code);
    desk.add(6, 5, "/usr/bin/bwrap", &code);
    desk.add(7, 6, "/app/extra/vscode/code", &code);
    desk.add(8, 6, "/usr/bin/xdg-dbus-proxy", &code);
    for pid in [5, 7, 8] {
        assert_eq!(desk.key(pid), "com.visualstudio.code", "{pid}");
    }
    assert!(desk.is_system(6));
    // A snap, by its unit and by its path.
    let snap = app_unit("snap.firefox.firefox-0f7c8c4e-7a53-4d4e-9a54-5f8b1d1c2e3f.scope");
    let firefox = "/snap/firefox/4793/usr/lib/firefox/firefox";
    desk.add(10, USER, firefox, &snap).window();
    desk.add(11, USER, firefox, "/session-2.scope");
    assert_eq!(
        (desk.key(10), desk.key(11)),
        ("firefox_firefox".into(), "firefox_firefox".into())
    );
}

/// A unit alone proves nothing: what an app opens stays in its unit.
#[test]
fn a_unit_needs_a_second_sign() {
    let kde = app_unit("app-org.gnome.Nautilus@a1b2c3d4e5f60718293a4b5c6d7e8f90.service");
    let mut desk = Desk::new();
    desk.add(20, USER, "/opt/odd/nautilus-bin", &kde);
    desk.add(21, USER, "/opt/odd/files", &kde);
    assert_eq!(desk.key(20), "org.gnome.nautilus", "its name");
    assert_eq!(desk.key(21), "exe:/opt/odd/files", "nothing");
    // GNOME writes the pid of the program into the name of the unit.
    let gnome = app_unit("app-gnome-org.gnome.Nautilus-22.scope");
    desk.add(22, USER, "/opt/odd/files", &gnome).window();
    desk.add(23, USER, "/opt/odd/other", &gnome);
    assert_eq!(desk.key(22), "org.gnome.nautilus", "its pid");
    assert_eq!(desk.key(23), "exe:/opt/odd/other");
    // `python3 main.py`: neither the entry nor the process has a name.
    let python = "/usr/bin/python3.12";
    desk.entries.push(entry("org.x.Main", ""));
    let main = app_unit("app-org.x.Main@a1b2c3d4e5f60718293a4b5c6d7e8f90.service");
    desk.add(30, USER, python, &main);
    desk.add(31, USER, python, &main);
    assert_eq!(desk.key(30), "org.x.main", "the oldest one");
    assert_eq!(desk.key(31), format!("exe:{python}"));
}

#[test]
fn programs_in_a_terminal_have_own_rows() {
    let mut desk = Desk::new();
    let tab = with_terminal(&mut desk);
    desk.add(3, 2, NODE, &tab);
    desk.add(4, 3, NODE, &tab);
    // Left running after its shell ended.
    desk.add(5, USER, NODE, &tab);
    // A window makes it an app, whoever started it.
    desk.add(6, 2, "/usr/bin/mpv", &tab).window();
    assert_eq!(desk.key(1), "org.gnome.terminal");
    assert!(!desk.row(1).own_row);
    assert_eq!(desk.row(2), own_row("exe:/usr/bin/bash", "bash"));
    // Two programs that run in Node: each has its own row.
    for (pid, first) in [(3, 3), (4, 3), (5, 5)] {
        let key = format!("exe:{first}:/usr/bin/node");
        let row = own_row(&key, &format!("node ({first})"));
        assert_eq!(desk.row(pid), row, "{pid}");
    }
    assert_eq!(desk.key(6), "exe:/usr/bin/mpv");
    assert!(!desk.row(6).own_row);
    // Its name is like that of the terminal, but it runs in a tab.
    desk.add(7, USER, "/home/u/bin/terminal", &tab);
    assert!(desk.row(7).own_row);
}

#[test]
fn programs_in_an_editor_have_own_rows() {
    let node = |pid| {
        own_row(
            &format!("exe:{pid}:/usr/bin/node"),
            &format!("node ({pid})"),
        )
    };
    // One unit for the editor and its terminal; one entry known by program, and
    // one only by its unit (Snap, Flatpak).
    let snap = "snap.code.code-0f7c8c4e-7a53-4d4e-9a54-5f8b1d1c2e3f.scope";
    for (unit, editor, key) in [
        ("app-gnome-code-1.scope", CODE, "code"),
        (snap, "/snap/code/170/usr/share/code/code", "code_code"),
        (
            "app-flatpak-com.visualstudio.code-1.scope",
            "/app/extra/vscode/code",
            "com.visualstudio.code",
        ),
    ] {
        let unit = app_unit(unit);
        let mut desk = Desk::new();
        desk.add(1, USER, editor, &unit).window();
        desk.add(2, 1, editor, &unit);
        desk.add(3, 2, "/usr/bin/bash", &unit);
        desk.add(4, 3, NODE, &unit);
        // The program that it lost: older ones first, so 1 stays the host.
        desk.add(5, USER, NODE, &unit);
        assert_eq!(
            (desk.key(1), desk.key(2)),
            (key.into(), key.into()),
            "{key}"
        );
        assert!(desk.row(3).own_row, "{key}");
        assert_eq!((desk.row(4), desk.row(5)), (node(4), node(5)), "{key}");
    }
}

/// Rule 9 without units: only the parents tell.
#[test]
fn rule_9_own_rows_by_parents() {
    let session = "/user.slice/user-1000.slice/session-2.scope";
    let mut desk = Desk::new();
    desk.add(1, USER, "/usr/bin/gnome-terminal", session)
        .window();
    desk.add(2, 1, "/usr/bin/bash", session);
    desk.add(3, 2, NODE, session);
    // An app that the person started there, with a program of its own.
    desk.add(4, 2, CHROME, session).window();
    desk.add(5, 4, "/usr/bin/xdg-helper", session);
    desk.add(6, 2, "/usr/bin/mpv", session).window();
    assert_eq!(desk.row(2), own_row("exe:/usr/bin/bash", "bash"));
    assert_eq!(desk.row(3), own_row("exe:/usr/bin/node", "node"));
    assert_eq!(desk.key(5), "google-chrome");
    assert_eq!(desk.key(6), "exe:/usr/bin/mpv");
    // The same without a terminal, but only a part of Chrome joins it.
    desk.add(7, USER, CHROME, session);
    desk.add(8, 7, "/usr/bin/xdg-helper", session);
    desk.add(11, 7, "/opt/other/tool", session);
    assert_eq!(desk.key(8), "google-chrome");
    assert_eq!(desk.key(11), "exe:/opt/other/tool");
    // A game that Steam started, Steam being started from the terminal.
    let steam = "/home/u/.local/share/Steam";
    let game = format!("{steam}/steamapps/common/Hades/hades");
    desk.add(9, 2, &format!("{steam}/ubuntu12_32/steam"), session);
    desk.add(10, 9, &game, session);
    assert_eq!(desk.key(9), "steam");
    assert_eq!(desk.key(10), format!("exe:{game}"));
}

#[test]
fn rule_9_paths_and_names() {
    let mut desk = Desk::new();
    let session = "/session-2.scope";
    desk.add(1, USER, "/usr/bin/syncthing", session);
    let row = desk.row(1);
    assert_eq!(
        (row.key.as_str(), row.name.as_str()),
        ("exe:/usr/bin/syncthing", "syncthing")
    );
    assert_eq!(row.bundle_id, None);
    assert_eq!(
        row.bundle_path.as_deref(),
        Some(Path::new("/usr/bin/syncthing"))
    );
    // The folder of an AppImage is new at every start.
    desk.add(2, USER, "/tmp/.mount_ObsidiAb12Cd/obsidian", session)
        .window();
    assert_eq!(desk.key(2), "name:obsidian");
    // No path, nobody above but the system: its name.
    desk.add(3, 9999, "/x/secret", session).refused();
    let row = desk.row(3);
    assert_eq!(
        (row.key.as_str(), row.bundle_path.as_deref()),
        ("name:secret", Some(Path::new("secret")))
    );
}

/// Closing the starter must never touch these.
#[test]
fn a_program_with_its_own_window_leaves_its_starter() {
    let mut desk = Desk::new();
    let toolbox = "/home/u/.local/share/JetBrains/Toolbox";
    let unit = app_unit(r"app-gnome-jetbrains\x2dtoolbox-1.scope");
    desk.add(1, USER, &format!("{toolbox}/bin/jetbrains-toolbox"), &unit)
        .window();
    desk.add(2, 1, &format!("{toolbox}/apps/intellij/bin/idea"), &unit)
        .window();
    desk.add(
        3,
        2,
        &format!("{toolbox}/apps/intellij/bin/fsnotifier"),
        &unit,
    );
    assert_eq!(desk.key(1), "jetbrains-toolbox");
    // The terminal of the IDE, in the unit of Toolbox.
    desk.add(4, 2, "/usr/bin/bash", &unit);
    assert_eq!(desk.row(4), own_row("exe:/usr/bin/bash", "bash"));
    let idea = format!("exe:{toolbox}/apps/intellij/bin/idea");
    assert_eq!(desk.key(2), idea);
    assert_eq!(desk.key(3), idea);

    // Without a known window its desktop entry says the same.
    for p in &mut desk.procs {
        p.facts.window = false;
    }
    assert_eq!(desk.key(2), "jetbrains-toolbox", "nothing tells them apart");
    let mut entry = desk.entries[0].clone();
    entry.id = "jetbrains-idea-1234".into();
    entry.program = Some(format!("{toolbox}/apps/intellij/bin/idea").into());
    desk.entries.push(entry);
    assert_eq!(desk.key(2), "jetbrains-idea-1234");
    assert_eq!(desk.key(3), "jetbrains-idea-1234");

    // `lutris-wrapper` (11) ends its game when it is ended.
    let unit = app_unit("app-gnome-net.lutris.Lutris-10.scope");
    desk.add(10, USER, "/usr/bin/python3.12", &unit).window();
    desk.add(11, 10, "/usr/bin/python3.12", &unit);
    desk.add(12, 11, "/home/u/Games/Hollow/hollow", &unit)
        .window();
    assert_eq!(desk.key(10), "net.lutris.lutris");
    let game = "exe:/home/u/Games/Hollow/hollow";
    assert_eq!((desk.key(11), desk.key(12)), (game.into(), game.into()));
}

#[test]
fn steam() {
    let steam = "/home/u/.local/share/Steam";
    let unit = app_unit("app-gnome-steam-1.scope");
    let mut desk = Desk::new();
    desk.add(1, USER, &format!("{steam}/ubuntu12_32/steam"), &unit);
    desk.add(2, 1, &format!("{steam}/ubuntu12_64/steamwebhelper"), &unit)
        .window();
    let game = format!("{steam}/steamapps/common/Hades");
    desk.add(3, 1, &format!("{game}/hades"), &unit);
    desk.add(4, 3, &format!("{game}/bin/report"), &unit);
    assert_eq!((desk.key(1), desk.key(2)), ("steam".into(), "steam".into()));
    assert_eq!(desk.key(3), format!("exe:{game}/hades"));
    assert_eq!(desk.row(4), desk.row(3));
}

/// Its 15 letters are also the start of `cosmic-settings-daemon`.
#[test]
fn a_whole_name_is_no_cut_name() {
    let mut desk = Desk::new();
    let unit = app_unit("app-cosmic-x-1.scope");
    desk.add(1, USER, "/usr/bin/cosmic-settings", &unit);
    desk.add(2, USER, "/usr/bin/cosmic-settings-daemon", &unit);
    assert_eq!(desk.key(1), "exe:/usr/bin/cosmic-settings");
    assert!(desk.is_system(2));
}
