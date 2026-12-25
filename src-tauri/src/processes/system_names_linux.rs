//! PURE: the programs that are part of a Linux desktop (SPEC-0032 §3.10), for two
//! questions. "Is it the system?" (`is_system`, rule 4 of §3.5): it goes to the
//! system row, so no row can quit it. "Is it never quit?" (`never_quit_*`, the
//! deny-list): the same names, compared more widely because they are the last
//! guard, and `IDS`. The names are from memory: none was seen running.

/// The programs that hold a session: it ends with them, and every open app too.
/// Whatever started one of them started the session, so its ancestors are part of
/// the system as well. `*` ends a prefix.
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
    "plasma_session",
    "fluxbox",
    "icewm*",
    "jwm",
    "enlightenment",
    "enlightenment_start",
    "herbstluftwm",
    "xmonad*",
    "dwm",
    "fvwm*",
    "spectrwm",
    "wmaker",
    "compiz",
    "metacity",
    "weston",
    "startdde",
    "dde-session*",
    "deepin-kwin*",
    "ukui-session*",
    "ukui-kwin*",
    "ukwm",
];

/// The other parts of a desktop.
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
/// the program (`org.kde.plasmashell` does). Only for the deny-list: a program is
/// found by its name, and these are the keys of rows.
const IDS: &[&str] = &["org.gnome.shell*", "org.freedesktop.impl.portal.*"];

/// The kernel cuts the name of a process to this many bytes.
const CUT: usize = 15;

/// How a process is called.
#[derive(Clone, Copy, Debug)]
pub struct Called<'a> {
    /// The name of its file, if the path is known.
    pub file: Option<&'a str>,
    /// The name in `stat`, which may be cut.
    pub process: &'a str,
}

impl Called<'_> {
    fn is_one_of(&self, names: &[&str]) -> bool {
        let Some(file) = self.file else {
            return any(names, self.process, true);
        };
        // A Python program is only known by the name of its process. But
        // `cosmic-settings`, an app, is no cut `cosmic-settings-daemon`: the name
        // of its process is the start of its file's.
        let may_be_cut = !file.starts_with(self.process);
        any(names, file, false) || any(names, self.process, may_be_cut)
    }
}

pub fn is_session(called: &Called) -> bool {
    called.is_one_of(SESSION)
}

pub fn is_system(called: &Called) -> bool {
    is_session(called) || called.is_one_of(SERVICES)
}

/// `name` is a file name.
pub fn never_quit_file(name: &str) -> bool {
    listed(name, false)
}

/// `name` is what `stat` says, so it may be cut.
pub fn never_quit_process(name: &str) -> bool {
    listed(name, true)
}

/// `id` is the id of a desktop entry: `org.kde.plasmashell`, `gnome-shell`.
pub fn never_quit_id(id: &str) -> bool {
    let last = id.rsplit('.').next().unwrap_or(id);
    listed(id, false) || listed(last, false) || any(IDS, &id.to_lowercase(), false)
}

/// Without case, because the key of a desktop entry is in lower case.
fn listed(name: &str, cut: bool) -> bool {
    let name = name.to_lowercase();
    let mut names = SESSION.iter().chain(SERVICES);
    names.any(|pattern| matches(&pattern.to_lowercase(), &name, cut))
}

fn any(patterns: &[&str], name: &str, cut: bool) -> bool {
    patterns.iter().any(|pattern| matches(pattern, name, cut))
}

/// `name` is what `pattern` names, or with `cut` its first 15 bytes.
fn matches(pattern: &str, name: &str, cut: bool) -> bool {
    let (want, prefix) = match pattern.strip_suffix('*') {
        Some(start) => (start, true),
        None => (pattern, false),
    };
    let whole = name == want || (prefix && name.starts_with(want));
    whole || (cut && name.len() == CUT && want.len() > CUT && want.starts_with(name))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Every name: with something behind it where the list allows that.
    pub fn all_names() -> impl Iterator<Item = String> {
        let names = SESSION.iter().chain(SERVICES);
        names.flat_map(|pattern| match pattern.strip_suffix('*') {
            Some(start) => vec![start.to_owned(), format!("{start}-and-more")],
            None => vec![(*pattern).to_owned()],
        })
    }

    pub fn cut(name: &str) -> &str {
        &name[..name.len().min(CUT)]
    }

    fn file(name: &str) -> Called<'_> {
        Called {
            file: Some(name),
            process: cut(name),
        }
    }

    fn process(name: &str) -> Called<'_> {
        Called {
            file: None,
            process: name,
        }
    }

    /// AC-8: the table of §3.10 and the lists are the same, so a name can neither
    /// be lost here nor be missing there.
    #[test]
    fn the_spec_has_the_same_names() {
        let spec =
            include_str!("../../../docs/specs/SPEC-0032-windows-linux-processes-and-quit.md");
        let row = spec
            .lines()
            .find_map(|line| line.strip_prefix("| Linux names | "));
        let row = row.expect("the row").trim_end_matches([' ', '|']);
        let row = row.replace('\\', "");
        let names = |part: &str| -> Vec<String> {
            let names = part.split(',').map(|name| name.trim().to_owned());
            names.collect()
        };
        let (session, services) = row.split_once(';').expect("two parts");
        assert_eq!(names(session), SESSION);
        assert_eq!(names(services), SERVICES);
    }

    #[test]
    fn every_name_whole_and_cut() {
        for name in all_names() {
            assert!(is_system(&file(&name)), "{name}");
            assert!(is_system(&process(cut(&name))), "{name}, cut");
            // A Python program: the file is Python's.
            let script = Called {
                file: Some("python3.12"),
                process: cut(&name),
            };
            assert!(is_system(&script), "{name}, a script");
        }
        for name in ["gnome-session-b", "xdg-desktop-por", "cosmic-app-libr"] {
            assert!(is_system(&process(name)), "{name}");
        }
        assert!(is_session(&process("gnome-session-b")));
        // Without a desktop around them: the session is these programs.
        for name in [
            "fluxbox",
            "icewm-session",
            "xmonad-x86_64-linux",
            "enlightenment_start",
            "deepin-kwin_x11",
            "ukui-kwin_x11",
            "weston",
        ] {
            assert!(is_session(&file(name)), "{name}");
        }
        assert!(!is_session(&file("plasmashell")));
    }

    #[test]
    fn apps_are_not_the_system() {
        for name in [
            "nautilus",
            "chrome",
            "bash",
            "i3status",
            "kwrite",
            "gnome-calculator",
            "gnome-terminal-server",
            "cosmic-term",
            // 15 letters, and the start of `cosmic-settings-daemon`.
            "cosmic-settings",
            "cosmic-app",
            "swaybg",
            "weston-terminal",
            "dde-file-manager",
            "",
        ] {
            assert!(!is_system(&file(name)), "{name}");
        }
        // Without a file nobody can tell, and hiding an app is the smaller mistake.
        assert!(is_system(&process("cosmic-settings")));
    }
}
