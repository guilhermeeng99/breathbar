//! PURE: what Breathbar never quits on Linux (SPEC-0032 §3.10). In the lists,
//! `*` at the end stands for any ending.

use std::path::Path;

use super::deny::{DenyContext, DenyReason};

/// Pids up to this one are init and pid 0.
pub const SYSTEM_PIDS: i32 = 1;

/// The kernel cuts the name of a process to this many characters.
const COMM: usize = 15;

/// Desktops, compositors and window managers. The session ends with them.
const SESSION: &[&str] = &[
    "gnome-shell*",
    "gnome-session*",
    "startplasma*",
    "kwin*",
    "cinnamon*",
    "mate-session",
    "xfce4-session",
    "lxqt-session",
    "lxsession",
    "cosmic-session",
    "cosmic-comp",
    "budgie-*",
    "gala",
    "Xorg",
    "sway",
    "Hyprland",
    "labwc",
    "niri",
    "i3",
    "openbox",
    "bspwm",
    "awesome",
    "qtile",
    "river",
    "wayfire",
];

/// What a session needs to work: buses, sound, keyrings, panels, portals.
const SERVICES: &[&str] = &[
    "systemd*",
    "(sd-pam)",
    "dbus-daemon",
    "dbus-broker*",
    "gdm-*",
    "xinit",
    "startx",
    "mutter*",
    "gsd-*",
    "cosmic-panel",
    "cosmic-applet*",
    "cosmic-bg",
    "cosmic-osd",
    "cosmic-launcher",
    "cosmic-app-library",
    "cosmic-workspaces",
    "cosmic-notifications",
    "cosmic-settings-daemon",
    "cosmic-idle",
    "cosmic-greeter*",
    "Xwayland",
    "plasmashell",
    "ksmserver",
    "kded5",
    "kded6",
    "csd-*",
    "mate-panel",
    "mate-settings-daemon",
    "marco",
    "xfce4-panel",
    "xfwm4",
    "xfdesktop",
    "xfsettingsd",
    "lxqt-panel",
    "lxpanel",
    "wingpanel",
    "ksecretd",
    "pipewire*",
    "wireplumber",
    "pulseaudio",
    "xdg-desktop-portal*",
    "xdg-document-portal",
    "xdg-permission-store",
    "at-spi*",
    "ibus-*",
    "fcitx5",
    "gvfsd*",
    "polkit*",
    "gnome-keyring-daemon",
    "kwalletd*",
    "ssh-agent",
    "gpg-agent",
];

/// Desktop entries of parts of the desktop whose id does not end in the name of
/// the program (`org.kde.plasmashell` does).
const IDS: &[&str] = &["org.gnome.shell*", "org.freedesktop.impl.portal.*"];

/// `name` is a part of the system. `cut`: it is the name of a process, which the
/// kernel may have shortened, and not a file name.
pub fn listed(name: &str, cut: bool) -> bool {
    starts_session(name, cut) || any(SERVICES, name, cut)
}

/// `name` is a program that a whole session hangs from.
#[allow(dead_code)] // rule 4 of SPEC-0032 §3.5 needs it
pub fn starts_session(name: &str, cut: bool) -> bool {
    any(SESSION, name, cut)
}

/// `Some(reason)` when the row must never be quit.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn check(
    key: &str,
    _bundle_path: Option<&Path>,
    pids: &[i32],
    ctx: &DenyContext,
) -> Option<DenyReason> {
    if pids.iter().any(|&pid| pid <= SYSTEM_PIDS) {
        return Some(DenyReason::Listed);
    }
    if key == ctx.self_key || pids.contains(&ctx.self_pid) {
        return Some(DenyReason::SelfApp);
    }
    let rest = key.strip_prefix("own:").unwrap_or(key);
    let hit = if let Some(path) = rest.strip_prefix("exe:") {
        listed(path.rsplit('/').next().unwrap_or(path), false)
    } else if let Some(name) = rest.strip_prefix("name:") {
        listed(name, true)
    } else {
        // A desktop entry: `org.kde.plasmashell`, `gnome-shell`.
        let last = rest.rsplit('.').next().unwrap_or(rest);
        listed(rest, false) || listed(last, false) || any(IDS, rest, false)
    };
    hit.then_some(DenyReason::Listed)
}

fn any(patterns: &[&str], name: &str, cut: bool) -> bool {
    patterns.iter().any(|pattern| matches(pattern, name, cut))
}

/// Without case, because the key of a desktop entry is in lower case.
fn matches(pattern: &str, name: &str, cut: bool) -> bool {
    let name = name.to_lowercase();
    let pattern = pattern.to_lowercase();
    let (want, prefix) = match pattern.strip_suffix('*') {
        Some(start) => (start, true),
        None => (pattern.as_str(), false),
    };
    if name == want || (prefix && name.starts_with(want)) {
        return true;
    }
    // The names of the lists are plain ASCII, so a cut at a byte is safe.
    cut && want.len() > COMM && name == want[..COMM]
}

#[cfg(test)]
mod tests {
    use super::super::tests::{SELF_KEY, SELF_PID, ctx};
    use super::*;

    /// The table of §3.10, written again: a name that is lost shows here.
    const TABLE: &str = "gnome-shell*, gnome-session*, startplasma*, kwin*, cinnamon*, \
        mate-session, xfce4-session, lxqt-session, lxsession, cosmic-session, cosmic-comp, \
        budgie-*, gala, Xorg, sway, Hyprland, labwc, niri, i3, openbox, bspwm, awesome, qtile, \
        river, wayfire; systemd*, (sd-pam), dbus-daemon, dbus-broker*, gdm-*, xinit, startx, \
        mutter*, gsd-*, cosmic-panel, cosmic-applet*, cosmic-bg, cosmic-osd, cosmic-launcher, \
        cosmic-app-library, cosmic-workspaces, cosmic-notifications, cosmic-settings-daemon, \
        cosmic-idle, cosmic-greeter*, Xwayland, plasmashell, ksmserver, kded5, kded6, csd-*, \
        mate-panel, mate-settings-daemon, marco, xfce4-panel, xfwm4, xfdesktop, xfsettingsd, \
        lxqt-panel, lxpanel, wingpanel, ksecretd, pipewire*, wireplumber, pulseaudio, \
        xdg-desktop-portal*, xdg-document-portal, xdg-permission-store, at-spi*, ibus-*, fcitx5, \
        gvfsd*, polkit*, gnome-keyring-daemon, kwalletd*, ssh-agent, gpg-agent";

    fn denied(key: &str) -> bool {
        check(key, None, &[500], &ctx()) == Some(DenyReason::Listed)
    }

    fn table(part: &str) -> impl Iterator<Item = &str> {
        part.split(", ").map(str::trim)
    }

    #[test]
    fn breathbar_and_the_first_pids() {
        let denied = |key, pids: &[i32]| check(key, None, pids, &ctx());
        for pid in [-1, 0, SYSTEM_PIDS] {
            assert_eq!(denied("exe:x", &[500, pid]), Some(DenyReason::Listed));
        }
        assert_eq!(denied(SELF_KEY, &[500]), Some(DenyReason::SelfApp));
        assert_eq!(denied("exe:x", &[SELF_PID]), Some(DenyReason::SelfApp));
        assert_eq!(denied("exe:x", &[SYSTEM_PIDS + 1]), None);
    }

    /// AC-8.
    #[test]
    fn names() {
        let (session, services) = TABLE.split_once("; ").expect("two parts");
        for (part, first) in [(session, true), (services, false)] {
            for pattern in table(part) {
                let base = pattern.trim_end_matches('*');
                let longer = pattern.ends_with('*').then(|| format!("{base}zz"));
                for name in std::iter::once(base.to_owned()).chain(longer) {
                    for key in [
                        format!("exe:/usr/libexec/{name}"),
                        format!("own:exe:/usr/bin/{name}"),
                        format!("name:{name}"),
                        name.to_lowercase(),
                    ] {
                        assert!(denied(&key), "{key}");
                    }
                    assert_eq!(starts_session(&name, false), first, "{name}");
                }
            }
        }
        for id in [
            "org.kde.plasmashell",
            "org.gnome.shell.extensions",
            "org.freedesktop.impl.portal.desktop.kde",
        ] {
            assert!(denied(id), "{id}");
        }
        for key in [
            "exe:/usr/bin/nautilus",
            "org.gnome.nautilus",
            "name:nautilus",
            "firefox_firefox",
            "exe:/usr/bin/swaylock",
            "exe:/usr/bin/i3status",
            "exe:/opt/gala-games/launcher",
            "own:exe:/usr/bin/ping",
            "org.gnome.settings",
        ] {
            assert!(!denied(key), "{key}");
        }
    }

    /// AC-8: `/proc/<pid>/stat` has at most 15 characters of the name.
    #[test]
    fn cut_names() {
        for pattern in table(&TABLE.replace("; ", ", ")) {
            let base = pattern.trim_end_matches('*');
            let whole = [base.to_owned(), format!("{base}-and-more")];
            let names = &whole[..if pattern.ends_with('*') { 2 } else { 1 }];
            for name in names {
                let cut: String = name.chars().take(COMM).collect();
                assert!(denied(&format!("name:{cut}")), "{cut}");
                assert!(denied(&format!("own:name:{cut}")), "{cut}");
            }
        }
        // A whole file name is no cut name: this one is an app of COSMIC.
        assert!(denied("name:cosmic-settings"));
        assert!(!denied("exe:/usr/bin/cosmic-settings"));
        assert!(!denied("name:xdg-desktop-po"), "one letter less");
    }
}
