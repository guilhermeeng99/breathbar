//! PURE: which folder belongs to one program of Linux (SPEC-0032 §3.5, "Install
//! folder"), and the keys of rule 9.

use super::place::{file_name, is_inside, steam_game};

/// The folders that hold programs of many makers.
#[derive(Clone, Debug, Default)]
pub struct Folders {
    /// With links resolved, as the paths of `/proc` are.
    home: Option<String>,
}

impl Folders {
    pub fn new(home: Option<String>) -> Self {
        Self {
            home: home.filter(|h| h.len() > 1 && h.starts_with('/')),
        }
    }

    /// The program's folder, without a last `bin`. `None`: a shared folder. An
    /// AppImage is one file wherever it lies, so it has none either.
    pub fn install_folder<'a>(&self, path: &'a str) -> Option<&'a str> {
        if is_appimage(path) {
            return None;
        }
        let (folder, _) = path.rsplit_once('/')?;
        if self.is_shared(folder) {
            return None;
        }
        // Steam has its programs in several folders of its own.
        let folder = ["/bin", "/ubuntu12_32", "/ubuntu12_64", "/steamrt64"]
            .iter()
            .find_map(|last| folder.strip_suffix(last))
            .unwrap_or(folder);
        (!self.is_shared(folder)).then_some(folder)
    }

    /// The name of the folder that one maker has among the shared folders of the
    /// system: `libreoffice` of `/usr/lib64/libreoffice/program/soffice.bin`.
    pub fn maker<'a>(&self, path: &'a str) -> Option<&'a str> {
        if self.is_personal(path) {
            return None;
        }
        let ends = path.match_indices('/').map(|(at, _)| &path[..at]);
        let folder = ends.into_iter().find(|folder| !self.is_shared(folder))?;
        Some(file_name(folder, '/'))
    }

    /// Where a person keeps files and games: at home, or on another disk.
    pub fn is_personal(&self, path: &str) -> bool {
        let home = self.home.as_deref();
        let mut roots = ["/mnt", "/media", "/run/media"].into_iter().chain(home);
        roots.any(|root| is_inside(path, root, '/'))
    }

    /// An installer put it there, as Steam does in `~/.local/share`: the folders
    /// that a person makes at home have no dot.
    pub fn is_installed(&self, path: &str) -> bool {
        let home = self.home.as_deref();
        let hidden = home.and_then(|h| path.strip_prefix(h)?.strip_prefix("/."));
        hidden.is_some() || !self.is_personal(path)
    }

    fn is_shared(&self, folder: &str) -> bool {
        if matches!(
            folder,
            "" | "/opt" | "/tmp" | "/usr" | "/usr/local" | "/snap"
        ) {
            return true;
        }
        if let Some(inside) = self.home.as_deref().and_then(|h| folder.strip_prefix(h)) {
            // AppImages and unpacked programs of any maker lie side by side here.
            let personal = matches!(
                inside,
                "" | "/bin"
                    | "/Applications"
                    | "/Desktop"
                    | "/Documents"
                    | "/Downloads"
                    | "/.cargo/bin"
                    | "/.local"
            );
            return personal || inside.strip_prefix("/.local/").is_some_and(is_common);
        }
        let below = |root| folder.strip_prefix(root).is_some_and(is_common);
        below("/usr/local/") || below("/usr/") || below("/")
    }
}

/// A folder of every system. Libraries can be in one more folder for the
/// processor (`lib/x86_64-linux-gnu`), and KDE's services in one for its version.
fn is_common(folder: &str) -> bool {
    let mut parts = folder.split('/').peekable();
    let first = parts.next();
    let library = matches!(first, Some("lib" | "lib32" | "lib64"));
    if !library && !matches!(first, Some("bin" | "sbin" | "libexec" | "games" | "share")) {
        return false;
    }
    if library && parts.next_if(|p| p.ends_with("-linux-gnu")).is_some() {
        parts.next_if_eq(&"libexec");
    }
    if library || first == Some("libexec") {
        parts.next_if(|p| matches!(*p, "kf5" | "kf6"));
    }
    parts.next().is_none()
}

/// An AppImage is one file that holds a whole app.
pub fn is_appimage(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".appimage")
}

/// A program inside an AppImage that runs: it is mounted here.
pub fn is_mounted(path: &str) -> bool {
    path.starts_with("/tmp/.mount_")
}

/// Rule 9: `exe:<path>`. The folder of an AppImage changes at every start, so its
/// programs go by name.
pub fn program_key(path: &str) -> String {
    let name = file_name(path, '/');
    if is_mounted(path) {
        format!("name:{name}")
    } else {
        format!("exe:{path}")
    }
}

/// `/snap/<name>` of a program below it.
pub fn snap_folder(path: &str) -> Option<&str> {
    let end = path.strip_prefix("/snap/")?.find('/')?;
    Some(&path[.."/snap/".len() + end])
}

/// The folder of a Steam game, or of a tool that runs games.
pub fn game_folder(path: &str) -> Option<&str> {
    steam_game(path, '/')
}

/// `folder` is that of Proton or of Steam's container, not that of a game.
pub fn is_game_tool(folder: &str) -> bool {
    let name = file_name(folder, '/');
    let valve = ["Proton", "SteamLinuxRuntime", "Steamworks"];
    folder
        .to_ascii_lowercase()
        .contains("/compatibilitytools.d/")
        || valve.iter().any(|tool| name.starts_with(tool))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_folders() {
        let folders = Folders::new(Some("/home/u".into()));
        for (path, folder) in [
            ("/opt/google/chrome/chrome", Some("/opt/google/chrome")),
            ("/usr/lib/firefox/firefox", Some("/usr/lib/firefox")),
            (
                "/usr/lib/libreoffice/program/soffice.bin",
                Some("/usr/lib/libreoffice/program"),
            ),
            (
                "/opt/android-studio/bin/studio",
                Some("/opt/android-studio"),
            ),
            ("/app/bin/app", Some("/app")),
            ("/snap/foo/12/bin/foo", Some("/snap/foo/12")),
            (
                "/tmp/.mount_ObsidiAb12/obsidian",
                Some("/tmp/.mount_ObsidiAb12"),
            ),
            (
                "/home/u/.local/share/JetBrains/Toolbox/bin/jetbrains-toolbox",
                Some("/home/u/.local/share/JetBrains/Toolbox"),
            ),
            ("/home/u/telegram/Telegram", Some("/home/u/telegram")),
            // Steam's programs are one app.
            (
                "/home/u/.local/share/Steam/ubuntu12_32/steam",
                Some("/home/u/.local/share/Steam"),
            ),
            (
                "/home/u/.local/share/Steam/ubuntu12_64/fossilize_replay",
                Some("/home/u/.local/share/Steam"),
            ),
            (
                "/nix/store/abc-firefox/bin/firefox",
                Some("/nix/store/abc-firefox"),
            ),
            // Shared, also after `bin` is dropped.
            ("/usr/bin/node", None),
            ("/bin/sh", None),
            ("/usr/local/bin/x", None),
            ("/usr/games/x", None),
            ("/usr/libexec/gnome-terminal-server", None),
            ("/usr/lib/x86_64-linux-gnu/x", None),
            ("/usr/lib64/x", None),
            // KDE's services, on Debian and elsewhere.
            ("/usr/lib/x86_64-linux-gnu/libexec/kactivitymanagerd", None),
            ("/usr/lib/x86_64-linux-gnu/libexec/kf6/kioworker", None),
            ("/usr/lib/aarch64-linux-gnu/libexec/kf5/kioslave5", None),
            ("/usr/lib/kf6/kioworker", None),
            ("/usr/libexec/kf6/kioworker", None),
            (
                "/usr/lib/x86_64-linux-gnu/opera/opera",
                Some("/usr/lib/x86_64-linux-gnu/opera"),
            ),
            ("/usr/share/kf6/x", Some("/usr/share/kf6")),
            ("/usr/share/x", None),
            ("/opt/x", None),
            ("/opt/bin/x", None),
            ("/tmp/x", None),
            ("/x", None),
            ("/home/u/x", None),
            ("/home/u/bin/x", None),
            ("/home/u/.local/bin/x", None),
            ("/home/u/.local/share/x", None),
            ("/home/u/.cargo/bin/rg", None),
            ("/home/u/Downloads/x", None),
            // One file, not a folder.
            ("/home/u/apps/Obsidian-1.5.AppImage", None),
            ("x", None),
        ] {
            assert_eq!(folders.install_folder(path), folder, "{path}");
        }
        // Without a home only its own folders are not known.
        let folders = Folders::new(None);
        assert_eq!(folders.install_folder("/usr/bin/node"), None);
        assert_eq!(folders.install_folder("/home/u/a/b"), Some("/home/u/a"));
    }

    #[test]
    fn keys_and_special_folders() {
        assert_eq!(program_key("/usr/bin/node"), "exe:/usr/bin/node");
        let mounted = "/tmp/.mount_ObsidiAb12Cd/usr/bin/obsidian";
        assert_eq!(program_key(mounted), "name:obsidian");
        let firefox = "/snap/firefox/4793/usr/lib/firefox/firefox";
        assert_eq!(snap_folder(firefox), Some("/snap/firefox"));
        assert_eq!(snap_folder("/snap/firefox"), None);
        assert_eq!(snap_folder("/usr/bin/snap"), None);
        let game = "/home/u/.steam/steam/steamapps/common/Hades";
        assert_eq!(game_folder(&format!("{game}/x64/Hades")), Some(game));
        assert!(!is_game_tool(game));
        for tool in [
            "/x/steamapps/common/Proton 9.0 (Beta)",
            "/x/steamapps/common/SteamLinuxRuntime_sniper",
            "/x/Steam/compatibilitytools.d/GE-Proton9-20",
        ] {
            assert!(is_game_tool(tool), "{tool}");
        }
    }

    #[test]
    fn makers() {
        let folders = Folders::new(Some("/home/u".into()));
        for (path, maker) in [
            ("/usr/lib64/firefox/firefox", Some("firefox")),
            (
                "/usr/lib/libreoffice/program/soffice.bin",
                Some("libreoffice"),
            ),
            ("/usr/lib/x86_64-linux-gnu/opera/opera", Some("opera")),
            ("/opt/onlyoffice/desktopeditors/x", Some("onlyoffice")),
            ("/usr/bin/firefox", None),
            ("/usr/libexec/x", None),
            ("/home/u/firefox/firefox", None),
            ("/mnt/games/x/x", None),
            ("x", None),
        ] {
            assert_eq!(folders.maker(path), maker, "{path}");
        }
        assert!(folders.is_personal("/run/media/u/disk/game"));
        assert!(!folders.is_personal("/app/bin/x"));
        assert!(folders.is_installed("/home/u/.local/share/Steam/steam"));
        assert!(folders.is_installed("/opt/x/x"));
        assert!(!folders.is_installed("/home/u/dev/steam"));
    }
}
