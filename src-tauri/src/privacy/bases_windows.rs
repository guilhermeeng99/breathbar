//! The user's folders on Windows (SPEC-0034 §3.5). Their links are followed by
//! hand: this runs at every start, and must not ask another computer, which may
//! be off, or the program of a cloud folder.

use std::fs::OpenOptions;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_NAME_NORMALIZED,
    GetFinalPathNameByHandleW,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_Public, FOLDERID_RoamingAppData,
    FOLDERID_Templates, FOLDERID_Videos, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
};
use windows::core::GUID;

use super::{Bases, Style, same_drive, without_verbatim};
use crate::privacy::resolve::{Look, resolve};

/// The longest path that the system can answer.
const LONGEST: usize = 32 * 1024;

/// Where the settings of the user say that the folder `id` is. Not whether it is
/// there: to answer that, the system would look, also on a server.
fn known(id: &GUID) -> Option<PathBuf> {
    // SAFETY: `id` lives for the call; no token means the user of this process.
    let text = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }.ok()?;
    // SAFETY: the call succeeded, so `text` ends with a NUL.
    let path = std::ffi::OsString::from_wide(unsafe { text.as_wide() });
    // SAFETY: the call allocated `text` for us, and it was copied.
    unsafe { CoTaskMemFree(Some(text.0.cast_const().cast())) };
    Some(path.into())
}

/// Junctions and mounted volumes are links too. The library opens the place
/// itself, never what it leads to.
fn look(path: &Path) -> Option<Look> {
    if !path.symlink_metadata().ok()?.file_type().is_symlink() {
        return Some(Look::Itself);
    }
    path.read_link().ok().map(Look::Link)
}

/// `path`, which has no link in it, with the names that the disk has: a path may
/// come with short names or another case, and the gate compares text. A cloud
/// folder is opened as what it is here, so its content stays where it is.
fn as_on_disk(path: &Path) -> Option<PathBuf> {
    let place = OpenOptions::new()
        .access_mode(0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(path)
        .ok()?;
    let mut buf = vec![0u16; LONGEST];
    // SAFETY: `place` is open, and the call writes at most the length of `buf`.
    let len = unsafe {
        GetFinalPathNameByHandleW(
            HANDLE(place.as_raw_handle()),
            &mut buf,
            FILE_NAME_NORMALIZED,
        )
    };
    // 0 is an error; a longer path gives the size that it needs.
    let name = buf.get(..len as usize).filter(|name| !name.is_empty())?;
    let name = String::from_utf16(name).ok()?;
    without_verbatim(&name).map(PathBuf::from)
}

/// Where folders may lead.
struct Drive {
    /// `C:\`.
    system: PathBuf,
    /// The gate refuses these with all that is in them, so nobody looks there.
    clouds: Vec<PathBuf>,
}

impl Drive {
    fn is_in_cloud(&self, path: &Path) -> bool {
        let style = Style::Windows;
        let mut inside = self.clouds.iter().filter_map(|c| style.below(path, c));
        inside.any(|mut rest| rest.next().is_some())
    }

    /// Where `path` really is. `None`: it is not there, or it is elsewhere, and
    /// nobody looked elsewhere.
    fn real(&self, path: Option<PathBuf>) -> Option<PathBuf> {
        let real = resolve(Style::Windows, &[&self.system], &path?, |at| {
            (!self.is_in_cloud(at)).then(|| look(at)).flatten()
        })?;
        as_on_disk(&real).filter(|real| same_drive(real, &self.system))
    }
}

pub fn find() -> Option<Bases> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
    // `C:` in the variable, `C:\` here.
    let mut system = std::env::var_os("SystemDrive")?;
    system.push("\\");
    let clouds = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"];
    let drive = Drive {
        system: system.into(),
        clouds: clouds.into_iter().filter_map(folder).collect(),
    };
    // The card shows the drive of Windows, so a home elsewhere is not scanned.
    let home = drive.real(known(&FOLDERID_Profile))?;
    // By name and where the name leads: `Documents` may be a junction. This only
    // resolves names; no folder is listed.
    let never = [
        &FOLDERID_Desktop,
        &FOLDERID_Documents,
        &FOLDERID_Pictures,
        &FOLDERID_Music,
        &FOLDERID_Videos,
        &FOLDERID_Public,
        &FOLDERID_Templates,
    ]
    .into_iter()
    .filter_map(known)
    .chain(drive.clouds.iter().cloned())
    .flat_map(|p| [drive.real(Some(p.clone())), Some(p)])
    .flatten()
    .collect();
    let downloads = known(&FOLDERID_Downloads).unwrap_or_else(|| home.join("Downloads"));
    Bases {
        style: Style::Windows,
        cache: None,
        data: None,
        local: drive.real(known(&FOLDERID_LocalAppData)),
        roaming: drive.real(known(&FOLDERID_RoamingAppData)),
        program_data: drive.real(folder("ProgramData")),
        downloads: drive.real(Some(downloads)),
        system: Some(drive.system),
        home,
        never,
    }
    .checked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage_scan::reader_tests::{Fixture, link};

    #[test]
    fn junctions_are_followed_on_the_drive() {
        let home = Fixture::new("bases");
        home.file("Files/Docs of Ana/x", 1);
        link(&home.at("Files/Docs of Ana"), &home.at("Documents"));
        link(&home.at("Files"), &home.at("Music"));
        home.file("OneDrive/Desktop/x", 1);
        link(&home.at("OneDrive/Desktop"), &home.at("Desktop"));
        let drive = Drive {
            system: home.0.ancestors().last().unwrap().into(),
            clouds: vec![home.at("OneDrive")],
        };
        let real = |path: PathBuf| drive.real(Some(path));
        let docs = Some(home.at("Files/Docs of Ana"));
        assert_eq!(real(home.at("Documents")), docs);
        // With the spelling of the disk.
        assert_eq!(real(home.at("music/DOCS OF ANA")), docs);
        assert_eq!(real(home.at("missing")), None);
        assert!(matches!(look(&home.at("Music")), Some(Look::Link(_))));
        assert_eq!(look(&home.at("Files")), Some(Look::Itself));
        assert_eq!(real(r"\\localhost\c$\Windows".into()), None);
        // The cloud folder itself, and nothing in it.
        assert_eq!(real(home.at("OneDrive")), Some(home.at("OneDrive")));
        assert_eq!(real(home.at("OneDrive/Desktop")), None);
        assert_eq!(real(home.at("Desktop")), None);
    }

    /// The same answers as with the check of the system, for folders that exist.
    #[test]
    fn known_folders_have_their_usual_places() {
        assert_eq!(known(&FOLDERID_Profile), dirs::home_dir());
        assert_eq!(known(&FOLDERID_LocalAppData), dirs::data_local_dir());
        assert_eq!(known(&FOLDERID_RoamingAppData), dirs::data_dir());
        assert!(known(&FOLDERID_Documents).is_some());
    }
}
