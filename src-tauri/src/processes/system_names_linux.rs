//! PURE: the programs that are part of a Linux desktop (SPEC-0032 §3.10). Rule 4
//! of §3.5 puts them in the system row and the deny-list never quits them. The
//! names are from memory: none was seen running.

/// The programs that hold a session. Whatever started one of them started the
/// session, so its ancestors are part of the system too. `*` ends a prefix.
pub const SESSION: &[&str] = &[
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

/// The other parts of a desktop.
pub const SERVICES: &[&str] = &[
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

/// The kernel cuts the name of a process to this many bytes.
const CUT: usize = 15;

/// `name` is a file name or the name of a process.
pub fn is_session(name: &str) -> bool {
    SESSION.iter().any(|p| matches(p, name))
}

pub fn is_system(name: &str) -> bool {
    is_session(name) || SERVICES.iter().any(|p| matches(p, name))
}

/// `name` is what `pattern` names, or its first 15 bytes.
fn matches(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix) || is_cut(prefix, name),
        None => name == pattern || is_cut(pattern, name),
    }
}

fn is_cut(full: &str, name: &str) -> bool {
    name.len() == CUT && full.len() > CUT && full.starts_with(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_whole_and_cut() {
        for pattern in SESSION.iter().chain(SERVICES) {
            let name = pattern.replace('*', "-x");
            assert!(is_system(&name), "{name}");
            let cut = &name[..name.len().min(CUT)];
            assert!(is_system(cut), "{cut}");
        }
        for name in ["gnome-session-b", "xdg-desktop-por", "cosmic-app-libr"] {
            assert!(is_system(name), "{name}");
        }
        assert!(is_session("gnome-session-b"));
        assert!(!is_session("plasmashell"));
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
            "cosmic-app",
            "swaybg",
            "",
        ] {
            assert!(!is_system(name), "{name}");
        }
    }
}
