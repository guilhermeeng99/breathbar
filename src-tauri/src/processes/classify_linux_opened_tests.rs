//! AC-6 on Linux: what an app opens for a person is no part of that app, although
//! it stays in the unit of the app. What it starts for itself is.

use super::*;

/// GLib gives no unit to what it opens, and `gio` has ended by then.
#[test]
fn slack_opens_firefox() {
    let entries = [
        ("firefox", "/usr/bin/firefox"),
        ("slack", "/usr/lib/slack/slack"),
    ];
    let program = "/usr/lib64/firefox/firefox";
    let unit = gnome("slack", 10);
    // The parent of Firefox: the session, a script that is still there, Slack.
    for parent in [USER, 15, 10] {
        let mut desk = desk(&entries);
        desk.add(10, USER, "/usr/lib/slack/slack", &unit).window();
        desk.add(11, 10, "/usr/lib/slack/slack", &unit).refused();
        desk.add(15, 10, "/usr/bin/dash", &unit).named("xdg-open");
        desk.add(20, parent, program, &unit).window();
        desk.add(21, 20, program, &unit).named("Isolated Web Co");
        let (slack, firefox) = match parent {
            15 => ("10 11", "15 20 21"),
            _ => ("10 11 15", "20 21"),
        };
        desk.check(&[
            &format!("firefox: {firefox}, asks 20"),
            &format!("slack: {slack}, asks 10"),
        ]);
    }
    // Slack has ended, and its unit has only Firefox.
    let mut desk = desk(&entries);
    desk.add(20, USER, program, &unit).window();
    desk.check(&["firefox: 20, asks 20"]);
}

#[test]
fn files_opens_libreoffice() {
    let unit = app_unit("dbus-:1.2-org.gnome.Nautilus@0.service");
    for (program, folder) in [
        ("/usr/bin/libreoffice", "/usr/lib64/libreoffice/program"),
        (
            "/usr/lib/libreoffice/program/soffice",
            "/usr/lib/libreoffice/program",
        ),
    ] {
        for parent in [USER, 10] {
            let mut desk = desk(&[
                ("libreoffice-startcenter", program),
                ("org.gnome.Nautilus", "/usr/bin/nautilus"),
            ]);
            desk.add(10, USER, "/usr/bin/nautilus", &unit).window();
            desk.add(20, parent, &format!("{folder}/oosplash"), &unit);
            desk.add(21, 20, &format!("{folder}/soffice.bin"), &unit)
                .window();
            desk.check(&[
                "libreoffice-startcenter: 20 21, asks 21",
                "org.gnome.nautilus: 10, asks 10",
            ]);
        }
    }
}

/// Nothing connects this program with its entry, whose program is a script.
#[test]
fn discord_opens_onlyoffice() {
    let office = "/opt/onlyoffice/desktopeditors/DesktopEditors";
    let discord = "/usr/share/discord/Discord";
    let unit = gnome("discord", 10);
    for parent in [USER, 12] {
        let mut desk = desk(&[
            ("discord", discord),
            (
                "onlyoffice-desktopeditors",
                "/usr/bin/onlyoffice-desktopeditors",
            ),
        ]);
        desk.entries[1].script = true;
        desk.add(10, USER, discord, &unit).window();
        desk.add(11, 10, discord, &unit).refused();
        desk.add(12, 10, "/usr/bin/dash", &unit).named("xdg-open");
        desk.add(20, parent, office, &unit).window();
        let (own, other) = match parent {
            USER => ("10 11 12", "20"),
            _ => ("10 11", "12 20"),
        };
        desk.check(&[
            &format!("discord: {own}, asks 10"),
            &format!("exe:{office}: {other}, asks 20"),
        ]);
        // Opened from the menu it has its entry.
        let unit = gnome(r"onlyoffice\x2ddesktopeditors", 30);
        desk.add(30, USER, office, &unit);
        assert_eq!(desk.key(30), "onlyoffice-desktopeditors");
    }
}

/// A file in a Flatpak or Snap is opened by the portal, in the portal's unit.
#[test]
fn the_portal_opens_an_app() {
    let mut desk = desk(&[
        ("libreoffice-startcenter", "/usr/bin/libreoffice"),
        ("org.mozilla.firefox", ""),
    ]);
    let firefox = app_unit("app-flatpak-org.mozilla.firefox-77.scope");
    desk.add(10, USER, "/usr/bin/bwrap", &firefox);
    desk.add(11, 10, "/usr/bin/bwrap", &firefox);
    desk.add(12, 11, "/app/lib/firefox/firefox", &firefox)
        .window();
    desk.add(13, 12, "/usr/bin/some-helper", &firefox);
    let portal = slice("session.slice/xdg-desktop-portal.service");
    desk.add(20, USER, "/usr/libexec/xdg-desktop-portal", &portal);
    let office = "/usr/lib/libreoffice/program";
    desk.add(21, 20, &format!("{office}/oosplash"), &portal);
    desk.add(22, 21, &format!("{office}/soffice.bin"), &portal)
        .window();
    // Without an entry: in a folder of its own, or a part of what was opened.
    desk.add(
        23,
        USER,
        "/opt/onlyoffice/desktopeditors/DesktopEditors",
        &portal,
    );
    desk.add(24, 22, "/usr/bin/some-helper", &portal);
    // The portal's own.
    desk.add(25, 20, "/usr/libexec/unlisted", &portal);
    desk.check(&[
        "exe:/opt/onlyoffice/desktopeditors/DesktopEditors: ends 23",
        "libreoffice-startcenter: 21 22 24, asks 22",
        "org.mozilla.firefox: 10 11 12 13, asks 12",
    ]);
    assert!(desk.is_system(20) && desk.is_system(25));
}

/// The parts of a Snap are in its own folder and in that of its base.
#[test]
fn a_snap_is_one_app() {
    let mut desk = desk(&[
        ("firefox_firefox", ""),
        ("slack", "/usr/lib/slack/slack"),
        ("vlc_vlc", ""),
    ]);
    let unit = app_unit("snap.vlc.vlc-0f7c8c4e-7a53-4d4e-9a54-5f8b1d1c2e3f.scope");
    desk.add(10, USER, "/snap/vlc/3777/usr/bin/vlc", &unit)
        .window();
    desk.add(11, 10, "/snap/core22/1122/usr/bin/some-helper", &unit);
    desk.add(12, 11, "/snap/vlc/3777/usr/bin/other", &unit);
    // Started by Slack, and not moved to a unit of its own.
    let unit = gnome("slack", 20);
    desk.add(20, USER, "/usr/lib/slack/slack", &unit).window();
    let firefox = "/snap/firefox/4793/usr/lib/firefox/firefox";
    desk.add(21, 20, firefox, &unit).window();
    desk.add(22, 20, "/snap/unknown/1/bin/unknown", &unit);
    desk.check(&[
        "exe:/snap/unknown/1/bin/unknown: ends 22",
        "firefox_firefox: 21, asks 21",
        "slack: 20, asks 20",
        "vlc_vlc: 10 11 12, asks 10",
    ]);
}

/// The process of the file serves the app its own files. Without it the app
/// crashes, so it is never alone in a row.
#[test]
fn an_appimage_is_one_app() {
    let file = "/home/u/Applications/balenaEtcher-1.19.AppImage";
    let program = "/tmp/.mount_balenaAb12Cd/balena-etcher";
    let mut desk = desk(&[]);
    desk.add(10, USER, program, SESSION).window();
    desk.add(11, 10, file, SESSION);
    desk.add(12, 10, program, SESSION).refused();
    desk.check(&["name:balena-etcher: 10 11 12, asks 10"]);
    // The other way round, with an entry for the file.
    let mut desk = super::desk(&[("flasher", file)]);
    desk.add(10, USER, file, SESSION);
    desk.add(11, 10, program, SESSION).window();
    desk.check(&["flasher: 10 11, asks 11"]);
}

/// A part in a folder of its own is known by the name of its maker.
#[test]
fn what_an_app_starts_for_itself() {
    let mut desk = desk(&[("gimp", "/usr/bin/gimp-2.10"), ("mpv", "/usr/bin/mpv")]);
    desk.add(10, USER, "/usr/bin/gimp-2.10", SESSION).window();
    let plug_in = "/usr/lib/gimp/2.0/plug-ins/script-fu/script-fu";
    desk.add(11, 10, plug_in, SESSION);
    desk.add(12, 10, "/usr/lib/qt6/libexec/QtWebEngineProcess", SESSION);
    desk.add(13, 10, "/usr/libexec/other/service", SESSION);
    // Another app, through a shell that waits for it, and two unknown programs.
    desk.add(20, 10, "/usr/bin/bash", SESSION);
    desk.add(21, 20, "/usr/bin/mpv", SESSION);
    desk.add(30, 10, "/usr/lib/other/tool", SESSION);
    desk.add(31, 30, "/usr/lib/other/bin/part", SESSION);
    desk.add(32, 10, "/home/u/tools/x/x", SESSION);
    desk.check(&[
        "exe:/home/u/tools/x/x: ends 32",
        "exe:/usr/lib/other/tool: ends 30 31",
        "gimp: 10 11 12 13, asks 10",
        "mpv: ends 20 21",
    ]);
    // The program that an app's own script starts is the app, with any name.
    let mut desk = super::desk(&[("tool", "/usr/bin/tool")]);
    desk.entries[0].script = true;
    desk.add(10, USER, "/usr/bin/bash", SESSION).named("tool");
    desk.add(11, 10, "/opt/maker/Other", SESSION).window();
    desk.check(&["tool: 10 11, asks 11"]);
}

/// A window that is known is enough, in a folder that says nothing.
#[test]
fn a_program_with_its_own_window() {
    let mut desk = desk(&[("org.gnome.Nautilus", "/usr/bin/nautilus")]);
    let unit = gnome("org.gnome.Nautilus", 10);
    desk.add(10, USER, "/usr/bin/nautilus", &unit);
    desk.add(11, 10, "/usr/bin/viewer", &unit).window();
    desk.add(12, 10, "/usr/bin/nautilus-preview", &unit)
        .window();
    let rows = [
        "exe:/usr/bin/viewer: 11, asks 11",
        "org.gnome.nautilus: 10 12, asks 12",
    ];
    assert_eq!(desk.rows(), rows.map(str::to_owned).into());
}

/// Breathbar opens web pages. Its helpers may hide their path.
#[test]
fn what_breathbar_starts() {
    let mut desk = desk(&[(SELF_KEY, "/usr/bin/breathbar")]);
    desk.add(10, ME, "/usr/bin/xdg-open", SESSION);
    desk.add(11, ME, "/usr/bin/some-helper", SESSION).refused();
    assert_eq!(desk.key(10), "exe:/usr/bin/xdg-open");
    assert_eq!(desk.key(11), SELF_KEY);
}

/// The first copy has no window, so it came into the row of the starter.
#[test]
fn a_program_that_starts_itself_again() {
    let vbox = "/usr/lib/virtualbox";
    let mut desk = desk(&[]);
    desk.add(10, USER, &format!("{vbox}/VBoxSVC"), SESSION);
    desk.add(11, 10, &format!("{vbox}/VirtualBoxVM"), SESSION);
    desk.add(12, 11, &format!("{vbox}/VirtualBoxVM"), SESSION)
        .window();
    let rows = [
        format!("exe:{vbox}/VBoxSVC: ends 10"),
        format!("exe:{vbox}/VirtualBoxVM: 11 12, asks 12"),
    ];
    assert_eq!(desk.rows(), rows.into());
}

/// A password manager hides its path as the helpers of a browser do.
#[test]
fn a_program_that_hides_its_path() {
    let mut desk = desk(&[
        ("org.keepassxc.KeePassXC", "/usr/bin/keepassxc"),
        ("slack", "/usr/lib/slack/slack"),
    ]);
    desk.add(10, USER, "/usr/lib/slack/slack", SESSION).window();
    desk.add(11, 10, "/usr/bin/keepassxc", SESSION).refused();
    desk.add(12, USER, "/usr/bin/keepassxc", SESSION).refused();
    desk.add(13, 10, "/usr/bin/secret-tool", SESSION).refused();
    desk.check(&[
        "org.keepassxc.keepassxc: ends 11 12",
        "slack: 10 13, asks 10",
    ]);
}
