//! PURE: which folder belongs to one program of Linux (SPEC-0032 §3.5, "Install
//! folder"), and the keys of rule 9.

use super::place::{file_name, steam_game};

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
        if path.to_ascii_lowercase().ends_with(".appimage") {
            return None;
        }
        let (folder, _) = path.rsplit_once('/')?;
        if self.is_shared(folder) {
            return None;
        }
        let folder = folder.strip_suffix("/bin").unwrap_or(folder);
        (!self.is_shared(folder)).then_some(folder)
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

/// A folder of every system, or its library folder (`lib/x86_64-linux-gnu`).
fn is_common(folder: &str) -> bool {
    const LIBRARIES: [&str; 3] = ["lib", "lib32", "lib64"];
    match folder.split_once('/') {
        None => {
            LIBRARIES.contains(&folder)
                || matches!(folder, "bin" | "sbin" | "libexec" | "games" | "share")
        }
        Some((lib, arch)) => LIBRARIES.contains(&lib) && arch.ends_with("-linux-gnu"),
    }
}

/// Rule 9: `exe:<path>`. The folder of an AppImage changes at every start, so its
/// programs go by name.
pub fn program_key(path: &str) -> String {
    let name = file_name(path, '/');
    if path.starts_with("/tmp/.mount_") {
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

/// A program below `steamapps/common/<game>/`.
pub fn game_folder(path: &str) -> Option<&str> {
    steam_game(path, '/')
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
    }
}
