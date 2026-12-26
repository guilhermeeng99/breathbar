//! What Breathbar opens on Windows (SPEC-0034 §3.8): only addresses and
//! programs of our own list. Called on a thread that may wait.

use std::path::{Component, Path, PathBuf};

use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    ILFindLastID, ILFree, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    SHOpenFolderAndSelectItems, SHParseDisplayName, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use crate::links_rules::by_parent;
use crate::storage_actions::reveal_plan::RevealPlan;

const RECYCLE_BIN: &str = "$Recycle.Bin";

/// The shell's calls need COM on their thread; dropped, it is let go again.
struct Apartment;

impl Apartment {
    fn enter() -> Option<Self> {
        // SAFETY: no pointer; a success (also "was already on") is balanced in
        // `drop`, on the same thread because the value never leaves it.
        let rc = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        rc.is_ok().then_some(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances the call that made this value.
        unsafe { CoUninitialize() };
    }
}

/// Opens `target` like a double click. No window of the shell on an error.
fn open(target: &HSTRING) -> bool {
    let Some(_com) = Apartment::enter() else {
        return false;
    };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // This thread has no message loop and ends soon, so the call must finish
        // here.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(target.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` has its real size, and its strings live for the call. The
    // mask asks for no process handle, so there is nothing to close.
    match unsafe { ShellExecuteExW(&raw mut info) } {
        Ok(()) => true,
        Err(e) => {
            log::warn!("links: not opened (code {:#x})", e.code().0);
            false
        }
    }
}

/// `url` is always a constant of ours: the project page, or a page of the
/// Settings app. `false`: nothing was opened.
pub fn open_url(url: &str) -> bool {
    open(&HSTRING::from(url))
}

/// `C:\Windows\System32\Taskmgr.exe`, by its whole path so that no other
/// program of that name can take its place.
fn task_manager() -> Option<PathBuf> {
    let mut buf = [0u16; 512];
    // SAFETY: the call writes at most the length of `buf`.
    let len = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    // 0 is an error, and a longer path gives the size that it needs.
    let folder = buf.get(..len).filter(|f| !f.is_empty())?;
    let folder = PathBuf::from(String::from_utf16(folder).ok()?);
    Some(folder.join("Taskmgr.exe"))
}

pub fn open_system_monitor() -> bool {
    task_manager().is_some_and(|path| open(&HSTRING::from(path.as_path())))
}

/// The Storage page of the Settings app.
pub fn open_storage() -> bool {
    open_url("ms-settings:storagesense")
}

/// A place of the shell's own tree of folders, freed at the end.
struct Pidl(*mut ITEMIDLIST);

impl Pidl {
    /// Only finds the item; nothing is opened.
    fn of(name: &HSTRING) -> Option<Self> {
        let mut id = std::ptr::null_mut();
        // SAFETY: the string and the out-pointer live for the call.
        let parsed = unsafe { SHParseDisplayName(name, None, &raw mut id, 0, None) };
        (parsed.is_ok() && !id.is_null()).then_some(Self(id))
    }
}

impl Drop for Pidl {
    fn drop(&mut self) {
        // SAFETY: the shell gave this list to us, and it is freed once.
        unsafe { ILFree(Some(self.0)) };
    }
}

/// One window of File Explorer on `folder` with `items` selected.
fn select_in(folder: &Path, items: &[&Path]) -> bool {
    let of = |path: &Path| Pidl::of(&HSTRING::from(path));
    let Some(parent) = of(folder) else {
        return false;
    };
    let found: Vec<Pidl> = items.iter().filter_map(|path| of(path)).collect();
    if found.is_empty() {
        return false;
    }
    let children: Vec<*const ITEMIDLIST> = found
        .iter()
        // SAFETY: the list is valid while `found` lives; the answer points into it.
        .map(|item| unsafe { ILFindLastID(item.0) }.cast_const())
        .collect();
    // SAFETY: `parent` and `found` outlive the call, and every child is the last
    // part of a list whose parent is `parent`.
    let shown = unsafe { SHOpenFolderAndSelectItems(parent.0, Some(&children), 0) };
    if let Err(e) = &shown {
        log::warn!("links: folder not shown (code {:#x})", e.code().0);
    }
    shown.is_ok() && found.len() == items.len()
}

fn is_recycle_bin(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c, Component::Normal(name) if name.eq_ignore_ascii_case(RECYCLE_BIN)))
}

/// Shows the folders of `plan` in File Explorer. The bin opens as itself: on the
/// disk its files have other names.
pub fn show(plan: &RevealPlan) -> bool {
    let paths: Vec<PathBuf> = plan
        .select
        .iter()
        .chain(&plan.open_folders)
        .cloned()
        .collect();
    if paths.iter().any(|p| is_recycle_bin(p)) {
        return open_url("shell:RecycleBinFolder");
    }
    let Some(_com) = Apartment::enter() else {
        return false;
    };
    let mut ok = !paths.is_empty();
    for (folder, items) in by_parent(&paths) {
        ok &= select_in(folder, &items);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bin_is_known_by_its_folder() {
        assert!(is_recycle_bin(Path::new(r"C:\$Recycle.Bin\S-1-5-21-1")));
        assert!(is_recycle_bin(Path::new(r"C:\$RECYCLE.BIN")));
        assert!(!is_recycle_bin(Path::new(r"C:\Users\ana\Downloads")));
    }

    #[test]
    fn task_manager_is_where_we_say() {
        let path = task_manager().unwrap();
        assert!(path.is_absolute() && path.is_file(), "{path:?}");
    }

    /// The names that `show` gives to the shell mean something to it. No window
    /// is opened.
    #[test]
    fn the_shell_knows_the_places() {
        let _com = Apartment::enter().unwrap();
        assert!(Pidl::of(&HSTRING::from("shell:RecycleBinFolder")).is_some());
        let dir = std::env::temp_dir();
        assert!(Pidl::of(&HSTRING::from(dir.as_path())).is_some());
        let missing = dir.join("breathbar-nothing-here");
        assert!(Pidl::of(&HSTRING::from(missing.as_path())).is_none());
        // Entering twice on one thread is balanced too.
        drop(Apartment::enter().unwrap());
        assert!(Pidl::of(&HSTRING::from(dir.as_path())).is_some());
    }
}
