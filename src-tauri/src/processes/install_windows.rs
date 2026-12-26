//! PURE: which folder belongs to one program of Windows, and the path in its
//! key (SPEC-0032 §3.5). Every path here is in lower case.

use super::place::{file_name, is_inside};

const SEP: char = '\\';

/// The folders that hold programs of many makers.
#[derive(Clone, Debug)]
pub struct Folders {
    windows: String,
    shared: Vec<String>,
}

impl Folders {
    /// `windows` is the Windows folder and `home` the user's. `moved` are folders
    /// of the user that may be elsewhere: the desktop, the documents, the
    /// downloads, the temporary files and `AppData`.
    pub fn new(windows: &str, home: Option<&str>, moved: &[String]) -> Self {
        let clean = |path: &str| path.trim_end_matches(SEP).to_lowercase();
        let mut shared: Vec<String> = moved.iter().map(|path| clean(path)).collect();
        if let Some(home) = home.map(clean).filter(|h| !h.is_empty()) {
            for below in [
                "",
                r"\desktop",
                r"\documents",
                r"\downloads",
                r"\appdata",
                r"\appdata\roaming",
                r"\appdata\locallow",
                r"\appdata\local",
                r"\appdata\local\programs",
                r"\appdata\local\temp",
                r"\appdata\local\microsoft\windowsapps",
                r"\.cargo\bin",
                r"\scoop\shims",
            ] {
                shared.push(format!("{home}{below}"));
            }
        }
        shared.retain(|path| !path.is_empty());
        Self {
            windows: clean(windows),
            shared,
        }
    }

    /// The program's folder, without a last `bin`. `None`: a shared folder.
    pub fn install_folder<'a>(&self, path: &'a str) -> Option<&'a str> {
        let (folder, _) = path.rsplit_once(SEP)?;
        if self.is_shared(folder) {
            return None;
        }
        let folder = folder.strip_suffix(r"\bin").unwrap_or(folder);
        (!self.is_shared(folder)).then_some(folder)
    }

    pub fn in_windows(&self, path: &str) -> bool {
        is_inside(path, &self.windows, SEP)
    }

    pub fn in_system_apps(&self, path: &str) -> bool {
        self.in_windows(path) && path[self.windows.len()..].starts_with(r"\systemapps\")
    }

    fn is_shared(&self, folder: &str) -> bool {
        // On any drive: people install to `D:\Program Files` too.
        let on_drive = match folder.as_bytes() {
            [_, b':', ..] => &folder[2..],
            // `\\server\share`, the root of a folder on another computer.
            [b'\\', b'\\', ..] if folder[2..].matches(SEP).count() <= 1 => "",
            _ => folder,
        };
        let common = matches!(
            on_drive,
            "" | r"\program files"
                | r"\program files (x86)"
                | r"\program files\common files"
                | r"\program files (x86)\common files"
                | r"\program files\windowsapps"
                | r"\programdata"
                | r"\programdata\chocolatey"
                | r"\programdata\chocolatey\bin"
        );
        common
            || folder == self.windows
            || self.in_windows(folder)
            || self.shared.iter().any(|s| s == folder)
    }

    /// The path that a key holds, so that a muted app stays muted after an
    /// update: the Windows folder by name, no folders of a version, and packages
    /// without version and processor.
    pub fn stable(&self, path: &str) -> String {
        let (start, rest) = if self.in_windows(path) {
            ("%systemroot%", &path[self.windows.len()..])
        } else {
            ("", path)
        };
        let name = file_name(rest, SEP);
        let folders = &rest[..rest.len() - name.len()];
        let mut out = start.to_owned();
        let mut in_packages = false;
        for folder in folders.split_inclusive(SEP) {
            let part = folder.trim_end_matches(SEP);
            if in_packages && let Some(package) = package(part) {
                out.push_str(&package);
                out.push(SEP);
            } else if !is_version(part) {
                out.push_str(folder);
            }
            in_packages = part == "windowsapps";
        }
        out + name
    }
}

/// Git, MSYS2 and Cygwin bring the tools of a whole Unix, side by side.
pub fn is_unix_tool(path: &str) -> bool {
    [r"\usr\bin\", r"\cygwin\bin\", r"\cygwin64\bin\"]
        .iter()
        .any(|folder| path.contains(folder))
}

/// `app-1.0.9012`, `131.0.2903.86`, `v2.1`.
fn is_version(folder: &str) -> bool {
    let rest = folder.strip_prefix("app-");
    let digits = rest.or(folder.strip_prefix('v')).unwrap_or(folder);
    let mut parts = 0;
    digits.split('.').all(|part| {
        parts += 1;
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())
    }) && parts > 1
}

/// `name_version_processor_resource_publisher` → `name_publisher`.
fn package(folder: &str) -> Option<String> {
    let parts: Vec<&str> = folder.split('_').collect();
    match parts[..] {
        [name, _, _, .., publisher] if parts.len() >= 5 => Some(format!("{name}_{publisher}")),
        _ => None,
    }
}

/// It is in a folder of store apps, so it may have an app id.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_packaged(path: &str) -> bool {
    path.to_lowercase().contains(r"\windowsapps\")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders() -> Folders {
        let moved = [r"D:\OneDrive\Desktop\".to_owned(), String::new()];
        Folders::new(r"C:\Windows", Some(r"C:\Users\Ana"), &moved)
    }

    #[test]
    fn install_folders() {
        for (path, folder) in [
            (
                r"c:\program files\google\chrome\application\chrome.exe",
                Some(r"c:\program files\google\chrome\application"),
            ),
            (
                r"c:\program files\git\bin\git.exe",
                Some(r"c:\program files\git"),
            ),
            (
                r"c:\users\ana\appdata\local\discord\app-1.0.9012\discord.exe",
                Some(r"c:\users\ana\appdata\local\discord\app-1.0.9012"),
            ),
            (r"d:\games\x\x.exe", Some(r"d:\games\x")),
            (r"\\nas\tools\x\x.exe", Some(r"\\nas\tools\x")),
            // Shared, also after `bin` is dropped.
            (r"c:\x.exe", None),
            (r"c:\bin\x.exe", None),
            (r"d:\program files\x.exe", None),
            (r"c:\program files (x86)\common files\x.exe", None),
            (r"c:\programdata\x.exe", None),
            (r"c:\windows\explorer.exe", None),
            (r"c:\windows\system32\ping.exe", None),
            (r"c:\windows\some\bin\x.exe", None),
            (r"c:\users\ana\x.exe", None),
            (r"c:\users\ana\downloads\setup.exe", None),
            (r"c:\users\ana\appdata\local\temp\x.exe", None),
            (r"c:\users\ana\appdata\local\programs\x.exe", None),
            (
                r"c:\users\ana\appdata\local\microsoft\windowsapps\python.exe",
                None,
            ),
            (r"d:\onedrive\desktop\x.exe", None),
            // One small starter for each installed program.
            (r"c:\users\ana\scoop\shims\node.exe", None),
            (r"c:\users\ana\.cargo\bin\rg.exe", None),
            (r"c:\programdata\chocolatey\bin\rg.exe", None),
            (r"c:\programdata\chocolatey\choco.exe", None),
            (
                r"c:\users\ana\scoop\apps\redis\current\redis-server.exe",
                Some(r"c:\users\ana\scoop\apps\redis\current"),
            ),
            (r"\\nas\tools\x.exe", None),
            ("x.exe", None),
        ] {
            assert_eq!(folders().install_folder(path), folder, "{path}");
        }
    }

    #[test]
    fn stable_path_table() {
        let f = folders();
        for (path, stable) in [
            (
                r"c:\windows\system32\ping.exe",
                r"%systemroot%\system32\ping.exe",
            ),
            (r"c:\windowsold\x.exe", r"c:\windowsold\x.exe"),
            (
                r"c:\users\ana\appdata\local\discord\app-1.0.9012\discord.exe",
                r"c:\users\ana\appdata\local\discord\discord.exe",
            ),
            (
                r"c:\program files\microsoft\edge\131.0.2903.86\msedge.exe",
                r"c:\program files\microsoft\edge\msedge.exe",
            ),
            (r"c:\go\v1.22\go.exe", r"c:\go\go.exe"),
            (
                r"c:\program files\windowsapps\microsoft.windowsterminal_1.21.3231.0_x64__8wekyb3d8bbwe\windowsterminal.exe",
                r"c:\program files\windowsapps\microsoft.windowsterminal_8wekyb3d8bbwe\windowsterminal.exe",
            ),
            // No version: one number, a name, or the program itself.
            (r"c:\app\7\x.exe", r"c:\app\7\x.exe"),
            (r"c:\python-3.12\python.exe", r"c:\python-3.12\python.exe"),
            (r"c:\tools\1.2", r"c:\tools\1.2"),
            (r"c:\a_b_c_d_e\x.exe", r"c:\a_b_c_d_e\x.exe"),
            ("x.exe", "x.exe"),
        ] {
            assert_eq!(f.stable(path), stable, "{path}");
        }
    }

    /// AC-7: an update keeps the key.
    #[test]
    fn a_new_version_keeps_the_key() {
        let f = folders();
        let discord = |v| {
            f.stable(&format!(
                r"c:\users\ana\appdata\local\discord\app-{v}\discord.exe"
            ))
        };
        assert_eq!(discord("1.0.9012"), discord("1.0.9200"));
        let store = |v| {
            f.stable(&format!(
                r"c:\program files\windowsapps\5319275a.whatsappdesktop_{v}_x64__cv1g1gvanyjgm\whatsapp.exe"
            ))
        };
        assert_eq!(store("2.2450.6.0"), store("2.2512.1.0"));
    }

    #[test]
    fn parts_of_windows_and_packages() {
        let f = folders();
        assert!(f.in_windows(r"c:\windows\system32\ping.exe"));
        assert!(!f.in_windows(r"c:\windows.old\x.exe"));
        assert!(f.in_system_apps(r"c:\windows\systemapps\shellexperiencehost_cw5n1h2txyewy\x.exe"));
        assert!(!f.in_system_apps(r"c:\windows\system32\x.exe"));
        assert!(is_packaged(
            r"C:\Program Files\WindowsApps\a_1.0_x64__b\a.exe"
        ));
        assert!(!is_packaged(r"C:\Program Files\a\a.exe"));
    }
}
