//! PURE: terminals and code editors of Linux, whose children get their own rows
//! (SPEC-0032 §3.5). The ids are from memory.

/// Ids of desktop entries, compared ASCII case-insensitively. The categories of
/// an entry add others (`Apps::is_dev_host`).
const DEV_HOSTS: &[&str] = &[
    "org.gnome.Terminal",
    "org.gnome.Console",
    "org.gnome.Ptyxis",
    "org.kde.konsole",
    "org.kde.yakuake",
    "xfce4-terminal",
    "mate-terminal",
    "qterminal",
    "terminator",
    "com.gexperts.Tilix",
    "guake",
    "kitty",
    "Alacritty",
    "com.mitchellh.ghostty",
    "org.wezfurlong.wezterm",
    "foot",
    "dev.warp.Warp",
    "code",
    "code-insiders",
    "codium",
    "cursor",
    "windsurf",
    "dev.zed.Zed",
    "android-studio",
    "com.google.AndroidStudio",
    "com.visualstudio.code",
    "com.vscodium.codium",
    "code_code",
    "lxterminal",
    "tilda",
    "tabby",
    "com.raggesilver.BlackBox",
    "com.system76.CosmicTerm",
    "io.elementary.terminal",
    "deepin-terminal",
    "xterm",
    "debian-xterm",
];

/// Every JetBrains IDE, from its own installer or from Flathub.
const PREFIXES: [&str; 2] = ["jetbrains-", "com.jetbrains."];

/// `id` is an app row's `bundle_id`: the id of the desktop entry.
pub fn is_dev_host(id: &str) -> bool {
    let starts = |p: &str| {
        id.len() > p.len() && id.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p))
    };
    DEV_HOSTS.iter().any(|h| h.eq_ignore_ascii_case(id)) || PREFIXES.into_iter().any(starts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminals_and_editors_in_any_case() {
        for id in DEV_HOSTS {
            assert!(is_dev_host(id), "{id}");
            assert!(is_dev_host(&id.to_ascii_uppercase()), "{id}");
        }
        for id in [
            "jetbrains-idea-ce",
            "com.jetbrains.PyCharm-Community",
            "JetBrains-goland",
        ] {
            assert!(is_dev_host(id), "{id}");
        }
        for id in [
            "google-chrome",
            "org.gnome.Nautilus",
            "jetbrains-",
            "com.jetbrains.",
            "code-server",
            "",
        ] {
            assert!(!is_dev_host(id), "{id}");
        }
        assert_eq!(DEV_HOSTS.len(), 37, "the table of §3.5");
    }
}
