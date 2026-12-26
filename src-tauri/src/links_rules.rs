//! PURE: what `links` decides before it asks the system (SPEC-0034 §3.8): which
//! installed tool, which windows, and the environment of a program that
//! Breathbar starts on Linux.

use std::path::{Path, PathBuf};

/// Programs that show what the computer is doing, best known first.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub const MONITORS: &[&str] = &[
    "org.gnome.SystemMonitor.desktop",
    "gnome-system-monitor.desktop",
    "org.kde.plasma-systemmonitor.desktop",
    "xfce4-taskmanager.desktop",
    "mate-system-monitor.desktop",
    "net.nokyan.Resources.desktop",
    "org.kde.ksysguard.desktop",
];

/// Programs that show what fills the disk and change nothing by themselves. Not
/// GNOME Disks: it formats drives.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub const DISK_TOOLS: &[&str] = &["org.gnome.baobab.desktop", "org.kde.filelight.desktop"];

/// The first installed program of `list`; on a KDE desktop those of KDE come
/// first. `desktop` is `$XDG_CURRENT_DESKTOP`, e.g. `ubuntu:GNOME`.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn choose<'a>(
    list: &[&'a str],
    desktop: &str,
    installed: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    let kde = desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE"));
    let mut order = list.to_vec();
    // Stable: `false` (a program of KDE, there) goes first.
    order.sort_by_key(|id| !(kde && id.starts_with("org.kde.")));
    order.into_iter().find(|id| installed(id))
}

/// What the file manager of the desktop did with a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub enum Answer {
    Shown,
    /// Nobody offers the service, or it cannot start.
    NoService,
    /// It may still open its window, so nothing else is tried.
    TooLate,
}

impl Answer {
    /// Whether something is shown, by it or by one of `others`, in their order.
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    pub fn or_else(self, others: &[&dyn Fn() -> bool]) -> bool {
        match self {
            Self::Shown => true,
            Self::TooLate => false,
            Self::NoService => others.iter().any(|open| open()),
        }
    }
}

/// One window per folder: the items to select in each, in the given order.
pub fn by_parent(paths: &[PathBuf]) -> Vec<(&Path, Vec<&Path>)> {
    let mut windows: Vec<(&Path, Vec<&Path>)> = Vec::new();
    for path in paths {
        let Some(parent) = path.parent() else {
            continue;
        };
        match windows.iter_mut().find(|(folder, _)| *folder == parent) {
            Some((_, items)) => items.push(path),
            None => windows.push((parent, vec![path])),
        }
    }
    windows
}

/// What the start script of an AppImage sets for the program inside. Another
/// program would look different, or think that it is this AppImage.
const OF_THE_APPIMAGE: [&str; 5] = ["GTK_THEME", "APPDIR", "APPIMAGE", "ARGV0", "OWD"];

/// The variables to change for a program that is not ours: a new value, or
/// `None` to unset it. `vars` is our environment and `appdir` is `$APPDIR`. A
/// program started from an AppImage must not load the AppImage's libraries.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn clean_env(
    vars: &[(String, String)],
    appdir: Option<&Path>,
) -> Vec<(String, Option<String>)> {
    // The start script, and Breathbar itself, choose X11 for our own windows.
    let mut out = vec![("GDK_BACKEND".to_owned(), None)];
    let Some(appdir) = appdir.and_then(Path::to_str) else {
        return out;
    };
    let appdir = appdir.trim_end_matches('/');
    if appdir.is_empty() {
        return out;
    }
    let is_inside = |part: &str| {
        part.strip_prefix(appdir)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    for (name, value) in vars.iter().filter(|(name, _)| name != "GDK_BACKEND") {
        if OF_THE_APPIMAGE.contains(&name.as_str()) {
            out.push((name.clone(), None));
        } else if value.split(':').any(is_inside) {
            // An empty part would mean the current folder.
            let rest: Vec<&str> = value
                .split(':')
                .filter(|part| !part.is_empty() && !is_inside(part))
                .collect();
            let rest = (!rest.is_empty()).then(|| rest.join(":"));
            out.push((name.clone(), rest));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_installed_tool_is_chosen() {
        let with = |installed: &'static [&'static str]| move |id: &str| installed.contains(&id);
        let both = with(&[
            "org.gnome.SystemMonitor.desktop",
            "org.kde.plasma-systemmonitor.desktop",
        ]);
        let gnome = Some("org.gnome.SystemMonitor.desktop");
        let kde = Some("org.kde.plasma-systemmonitor.desktop");
        assert_eq!(choose(MONITORS, "ubuntu:GNOME", both), gnome);
        assert_eq!(choose(MONITORS, "KDE", both), kde);
        assert_eq!(choose(MONITORS, "", both), gnome);
        // On KDE without its own tool, another one is better than none.
        let only_gnome = with(&["org.gnome.SystemMonitor.desktop"]);
        assert_eq!(choose(MONITORS, "KDE", only_gnome), gnome);
        assert_eq!(choose(MONITORS, "KDE", |_| false), None);
        let xfce = with(&["xfce4-taskmanager.desktop"]);
        assert_eq!(
            choose(MONITORS, "XFCE", xfce),
            Some("xfce4-taskmanager.desktop")
        );
    }

    /// It can format a drive, and it does not show what fills one.
    #[test]
    fn gnome_disks_is_no_disk_tool() {
        let only = |id: &str| id == "org.gnome.DiskUtility.desktop";
        assert_eq!(choose(DISK_TOOLS, "GNOME", only), None);
        let both = |_: &str| true;
        assert_eq!(
            choose(DISK_TOOLS, "KDE", both),
            Some("org.kde.filelight.desktop")
        );
        assert_eq!(
            choose(DISK_TOOLS, "GNOME", both),
            Some("org.gnome.baobab.desktop")
        );
    }

    /// Two windows for one click are worse than a message.
    #[test]
    fn another_way_only_when_nobody_answers() {
        let tried = std::cell::RefCell::new(Vec::new());
        let way = |name: &'static str, works: bool| {
            let tried = &tried;
            move || {
                tried.borrow_mut().push(name);
                works
            }
        };
        let (no, yes, last) = (way("no", false), way("yes", true), way("last", true));
        assert!(Answer::Shown.or_else(&[&yes]));
        assert!(!Answer::TooLate.or_else(&[&yes]));
        assert!(tried.borrow().is_empty());
        assert!(Answer::NoService.or_else(&[&no, &yes, &last]));
        assert_eq!(tried.take(), ["no", "yes"]);
        assert!(!Answer::NoService.or_else(&[&no]));
        assert!(!Answer::NoService.or_else(&[]));
    }

    #[test]
    fn one_window_per_folder() {
        let paths = ["/a/x", "/b/y", "/a/z", "/"].map(PathBuf::from);
        let got = by_parent(&paths);
        assert_eq!(
            got,
            [
                (Path::new("/a"), vec![Path::new("/a/x"), Path::new("/a/z")]),
                (Path::new("/b"), vec![Path::new("/b/y")]),
            ]
        );
    }

    fn env(vars: &[(&str, &str)], appdir: Option<&str>) -> Vec<(String, Option<String>)> {
        let vars: Vec<_> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        clean_env(&vars, appdir.map(Path::new))
    }

    /// The variables that the start script of our AppImage really sets.
    #[test]
    fn an_appimage_leaves_no_trace() {
        let mount = "/tmp/.mount_BreathAb12Cd";
        let at = |rel: &str| format!("{mount}{rel}");
        let vars = [
            ("APPDIR", at("")),
            ("APPIMAGE", "/home/ana/Breathbar.AppImage".into()),
            ("ARGV0", "./Breathbar.AppImage".into()),
            ("OWD", "/home/ana".into()),
            ("GDK_BACKEND", "x11".into()),
            ("GTK_THEME", "Adwaita:dark".into()),
            ("GTK_DATA_PREFIX", at("")),
            ("GTK_EXE_PREFIX", at("//usr")),
            ("GDK_PIXBUF_MODULE_FILE", at("/usr/lib/loaders.cache")),
            (
                "PATH",
                format!("{}:/usr/local/bin:/usr/bin", at("/usr/bin")),
            ),
            (
                "XDG_DATA_DIRS",
                format!(
                    "{}:{}:/usr/local/share:/usr/share",
                    at("/usr/share"),
                    at("/share")
                ),
            ),
            ("LD_LIBRARY_PATH", format!("{}::", at("/usr/lib"))),
            ("HOME", "/home/ana".into()),
            ("OTHER_MOUNT", at("x/usr/lib")),
        ];
        let vars: Vec<_> = vars.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let got = env(&vars, Some(mount));
        let of = |name: &str| {
            got.iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.as_deref())
        };
        for unset in [
            "APPDIR",
            "APPIMAGE",
            "ARGV0",
            "OWD",
            "GDK_BACKEND",
            "GTK_THEME",
            "GTK_DATA_PREFIX",
            "GTK_EXE_PREFIX",
            "GDK_PIXBUF_MODULE_FILE",
            "LD_LIBRARY_PATH",
        ] {
            assert_eq!(of(unset), Some(None), "{unset}");
        }
        assert_eq!(of("PATH"), Some(Some("/usr/local/bin:/usr/bin")));
        let data = Some(Some("/usr/local/share:/usr/share"));
        assert_eq!(of("XDG_DATA_DIRS"), data);
        // Not touched: our own values, and another folder with a longer name.
        assert_eq!((of("HOME"), of("OTHER_MOUNT")), (None, None));
        let backend = got.iter().filter(|(n, _)| n == "GDK_BACKEND").count();
        assert_eq!(backend, 1);
        // The same with a `/` at the end of `$APPDIR`.
        assert_eq!(env(&vars, Some(&at("/"))), got);
    }

    /// A theme that the user chose stays when there is no AppImage.
    #[test]
    fn without_an_appimage_only_the_backend_changes() {
        let vars = [("GTK_THEME", "Adwaita:dark"), ("PATH", "/usr/bin")];
        let want = [("GDK_BACKEND".to_owned(), None)];
        assert_eq!(env(&vars, None), want);
        assert_eq!(env(&vars, Some("")), want);
        assert_eq!(env(&vars, Some("/")), want);
    }
}
