//! What Breathbar opens on Linux (SPEC-0034 §3.8): only addresses and programs
//! of our own list. Called on a thread that may wait.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gio::prelude::*;

use crate::links_rules::{Answer, DISK_TOOLS, MONITORS, by_parent, choose, clean_env};
use crate::panel_dto::storage::LinksDto;
use crate::privacy::bases::{Base, Bases};
use crate::privacy::real_home;
use crate::storage_actions::reveal_plan::RevealPlan;

/// The service that file managers offer on the session bus.
const SERVICE: &str = "org.freedesktop.FileManager1";
const OBJECT: &str = "/org/freedesktop/FileManager1";
/// For all its calls together: the caller waits 5 s.
const TIMEOUT: Duration = Duration::from_secs(4);
/// The trash of all drives. On the disk it is two folders that say little.
const TRASH: &str = "trash:///";

/// Our environment without what belongs to us or to our AppImage.
fn context() -> gio::AppLaunchContext {
    let vars: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .collect();
    let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
    let context = gio::AppLaunchContext::new();
    for (name, value) in clean_env(&vars, appdir.as_deref()) {
        match value {
            Some(value) => context.setenv(name, value),
            None => context.unsetenv(name),
        }
    }
    context
}

/// Runs `launch` on a thread that is in `folder`: a program starts in the folder
/// of the thread that starts it. The start script of the AppImage put us inside
/// its mount, which goes away with us, and the others would stay in a dead folder.
/// Only this thread moves, because the WebView needs the folder in the mount.
fn launch_in(folder: &Path, launch: impl FnOnce() -> bool + Send) -> bool {
    let run = move || {
        // SAFETY: no memory is involved; from here on this thread, which ends
        // below, has a current folder of its own.
        if unsafe { libc::unshare(libc::CLONE_FS) } == 0 {
            let moved = std::env::set_current_dir(folder);
            if moved.or_else(|_| std::env::set_current_dir("/")).is_err() {
                log::debug!("links: the program starts in our folder");
            }
        } else {
            log::debug!("links: no folder of its own for this thread");
        }
        launch()
    };
    std::thread::scope(|scope| scope.spawn(run).join().unwrap_or(false))
}

/// In the home, where the desktop starts its programs too.
fn launch_at_home(launch: impl FnOnce() -> bool + Send) -> bool {
    let home = real_home().unwrap_or_else(|| "/".into());
    launch_in(&home, launch)
}

/// With the program that the user chose for such an address.
fn launch_uri(uri: &str) -> bool {
    launch_at_home(|| {
        match gio::AppInfo::launch_default_for_uri(uri, Some(&context())) {
            Ok(()) => true,
            Err(e) => {
                // The message may have a path.
                log::debug!("links: address not opened ({e})");
                false
            }
        }
    })
}

/// `url` is always a constant of ours: the project page. `false`: nothing was
/// opened.
pub fn open_url(url: &str) -> bool {
    launch_uri(url)
}

/// The installed program of `list` that fits this desktop.
fn find(apps: &[gio::AppInfo], list: &[&str]) -> Option<gio::AppInfo> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let with_id = |id: &str| apps.iter().find(|app| app.id().is_some_and(|i| i == id));
    let id = choose(list, &desktop, |id| with_id(id).is_some())?;
    with_id(id).cloned()
}

fn start(app: &gio::AppInfo) -> bool {
    match app.launch(&[], Some(&context())) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("links: program not started ({e})");
            false
        }
    }
}

fn launch(list: &[&str]) -> bool {
    launch_at_home(|| find(&gio::AppInfo::all(), list).is_some_and(|app| start(&app)))
}

/// The first system monitor of our list that is installed.
pub fn open_system_monitor() -> bool {
    launch(MONITORS)
}

/// The first disk usage tool of our list that is installed.
pub fn open_storage() -> bool {
    launch(DISK_TOOLS)
}

/// Which of the two tools exist here: the panel draws no button for the others.
pub fn detect() -> LinksDto {
    let apps = gio::AppInfo::all();
    LinksDto {
        system_monitor: find(&apps, MONITORS).is_some(),
        disk_tool: find(&apps, DISK_TOOLS).is_some(),
    }
}

fn uri(path: &Path) -> String {
    gio::File::for_path(path).uri().into()
}

fn uris(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| uri(path)).collect()
}

/// `method` of the file manager with these addresses.
fn ask_file_manager(method: &str, uris: Vec<String>, deadline: Instant) -> Answer {
    let left = deadline.saturating_duration_since(Instant::now());
    let Ok(left) = i32::try_from(left.as_millis()) else {
        return Answer::TooLate;
    };
    // 0 would be "no wait", and a negative number the system's 25 s.
    if left == 0 {
        return Answer::TooLate;
    }
    let bus = match gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        Ok(bus) => bus,
        Err(e) => {
            log::warn!("links: no session bus ({e})");
            return Answer::NoService;
        }
    };
    // The second one is a token of the desktop, which we do not have.
    let parameters = (uris, "").to_variant();
    let called = bus.call_sync(
        Some(SERVICE),
        OBJECT,
        SERVICE,
        method,
        Some(&parameters),
        None,
        gio::DBusCallFlags::NONE,
        left,
        gio::Cancellable::NONE,
    );
    match called {
        Ok(_) => Answer::Shown,
        Err(e) if e.matches(gio::IOErrorEnum::TimedOut) || e.matches(gio::DBusError::NoReply) => {
            log::warn!("links: the file manager did not answer in time");
            Answer::TooLate
        }
        Err(e) => {
            log::debug!("links: no {SERVICE} ({e})");
            Answer::NoService
        }
    }
}

/// Each with the program that the user chose for folders, also after one that
/// failed.
fn open_folders<'a>(folders: impl Iterator<Item = &'a Path>) -> bool {
    let mut ok = true;
    for folder in folders {
        ok &= launch_uri(&uri(folder));
    }
    ok
}

/// Shows the folders of `plan` in the file manager.
pub fn show(plan: &RevealPlan) -> bool {
    let trash = real_home().and_then(|home| Bases::of(&home).join(Base::Data, "Trash"));
    show_with(plan, trash.as_deref())
}

/// `trash`: the folder that opens as the trash of the desktop.
fn show_with(plan: &RevealPlan, trash: Option<&Path>) -> bool {
    let deadline = Instant::now() + TIMEOUT;
    let mut paths = plan.select.iter().chain(&plan.open_folders);
    if let Some(trash) = trash.filter(|trash| paths.any(|path| path == trash)) {
        // The file manager knows the address. We know it only with a module of
        // GNOME, which can be missing on KDE and seldom loads in our AppImage.
        let shown = ask_file_manager("ShowFolders", vec![TRASH.into()], deadline);
        return shown.or_else(&[&|| launch_uri(TRASH), &|| {
            launch_uri(&uri(&trash.join("files")))
        }]);
    }
    let mut ok = plan.paths() > 0;
    if !plan.select.is_empty() {
        let windows = by_parent(&plan.select);
        ok &= ask_file_manager("ShowItems", uris(&plan.select), deadline)
            .or_else(&[&|| open_folders(windows.iter().map(|(folder, _)| *folder))]);
    }
    if !plan.open_folders.is_empty() {
        let folders = &plan.open_folders;
        ok &= ask_file_manager("ShowFolders", uris(folders), deadline)
            .or_else(&[&|| open_folders(folders.iter().map(PathBuf::as_path))]);
    }
    ok
}

#[cfg(test)]
#[path = "links_linux_live_ci.rs"]
mod live_ci;

#[cfg(test)]
mod tests {
    use super::*;

    /// The rest of the program stays where the start script put it.
    #[test]
    fn only_the_program_that_starts_is_elsewhere() {
        let ours = std::env::current_dir().unwrap();
        let folder = std::env::temp_dir().canonicalize().unwrap();
        assert_ne!(ours, folder);
        assert!(launch_in(&folder, || {
            // A program gets the folder of the thread that starts it.
            let mut pwd = std::process::Command::new("pwd");
            let child = pwd.env_remove("PWD").output().unwrap();
            let child = String::from_utf8(child.stdout).unwrap();
            std::env::current_dir().unwrap() == folder && Path::new(child.trim_end()) == folder
        }));
        assert_eq!(std::env::current_dir().unwrap(), ours);
        // A home that is not there.
        assert!(launch_in(&folder.join("missing"), || {
            std::env::current_dir().unwrap() == Path::new("/")
        }));
        assert_eq!(std::env::current_dir().unwrap(), ours);
        assert!(!launch_in(&folder, || false));
    }
}
