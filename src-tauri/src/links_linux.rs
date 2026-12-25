//! What Breathbar opens on Linux (SPEC-0034 §3.8): only addresses and programs
//! of our own list. Called on a thread that may wait.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gio::prelude::*;

use crate::links_rules::{DISK_TOOLS, MONITORS, by_parent, choose, clean_env};
use crate::panel_dto::storage::LinksDto;
use crate::privacy::bases::{Base, Bases};
use crate::privacy::real_home;
use crate::storage_actions::reveal_plan::RevealPlan;

/// The service that file managers offer on the session bus.
const SERVICE: &str = "org.freedesktop.FileManager1";
const OBJECT: &str = "/org/freedesktop/FileManager1";
/// For all its calls together: the caller waits 5 s.
const TIMEOUT: Duration = Duration::from_secs(4);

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

/// With the program that the user chose for such an address.
fn launch_uri(uri: &str) -> bool {
    match gio::AppInfo::launch_default_for_uri(uri, Some(&context())) {
        Ok(()) => true,
        Err(e) => {
            // The message may have a path.
            log::debug!("links: address not opened ({e})");
            false
        }
    }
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

fn launch(list: &[&str]) -> bool {
    let Some(app) = find(&gio::AppInfo::all(), list) else {
        return false;
    };
    match app.launch(&[], Some(&context())) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("links: program not started ({e})");
            false
        }
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Shown,
    /// No file manager offers the service, or it cannot start.
    NoService,
    /// It may still open its window, so nothing else is tried.
    TooLate,
}

/// `method` of the file manager with the addresses of `paths`.
fn ask_file_manager(method: &str, paths: &[PathBuf], deadline: Instant) -> Answer {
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
    let uris: Vec<String> = paths
        .iter()
        .map(|path| gio::File::for_path(path).uri().into())
        .collect();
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
        ok &= launch_uri(&gio::File::for_path(folder).uri());
    }
    ok
}

/// Shows the folders of `plan` in the file manager. The trash opens as itself:
/// on the disk it is two folders that say little.
pub fn show(plan: &RevealPlan) -> bool {
    let trash = real_home().and_then(|home| Bases::of(&home).join(Base::Data, "Trash"));
    let mut paths = plan.select.iter().chain(&plan.open_folders);
    if trash.is_some_and(|trash| paths.any(|path| *path == trash)) {
        return launch_uri("trash:///");
    }
    let deadline = Instant::now() + TIMEOUT;
    let mut ok = plan.paths() > 0;
    if !plan.select.is_empty() {
        ok &= match ask_file_manager("ShowItems", &plan.select, deadline) {
            Answer::Shown => true,
            Answer::TooLate => false,
            Answer::NoService => {
                let windows = by_parent(&plan.select);
                open_folders(windows.iter().map(|(folder, _)| *folder))
            }
        };
    }
    if !plan.open_folders.is_empty() {
        ok &= match ask_file_manager("ShowFolders", &plan.open_folders, deadline) {
            Answer::Shown => true,
            Answer::TooLate => false,
            Answer::NoService => open_folders(plan.open_folders.iter().map(PathBuf::as_path)),
        };
    }
    ok
}

#[cfg(test)]
#[path = "links_linux_live_ci.rs"]
mod live_ci;
