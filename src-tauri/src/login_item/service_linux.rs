//! The autostart file of the user on Linux (SPEC-0035 §3.2): the thin calls behind the
//! switch. The rules are in `autostart.rs`.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::PathBuf;

use tauri::utils::platform::bundle_type;

use crate::atomic_file::write_atomic;
use crate::login_item::service::LoginService;
use crate::login_item::{RawError, autostart, package_line, packaged_exe};

/// Ours is below 1 KB; one that a desktop edited is not much larger.
const MAX_BYTES: u64 = 64 * 1024;
/// The code of Windows for a path that cannot be written, so both logs say the same.
const BAD_PATH: isize = 206;

/// The file is a field, so that a test can use its own.
pub struct PlatformService {
    exe: String,
    file: PathBuf,
}

impl PlatformService {
    /// `None` when there is no file. Another error is logged and counts as none too.
    fn text(&self) -> Option<String> {
        let mut text = String::new();
        let read =
            File::open(&self.file).and_then(|file| file.take(MAX_BYTES).read_to_string(&mut text));
        match read {
            Ok(_) => Some(text),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => {
                log::error!("login item: could not read the autostart file ({e})");
                None
            }
        }
    }
}

fn failed(op: &str, error: &io::Error) -> RawError {
    log::error!("login item: {op} failed ({error})");
    RawError {
        sm_domain: false,
        code: error.raw_os_error().unwrap_or(0) as isize,
    }
}

impl LoginService for PlatformService {
    fn status(&self) -> isize {
        autostart::status(self.text().as_deref(), &self.exe)
    }

    fn register(&self) -> Result<(), RawError> {
        let Some(entry) = autostart::entry(&self.exe) else {
            log::error!("login item: the program's path does not fit in an autostart file");
            return Err(RawError {
                sm_domain: false,
                code: BAD_PATH,
            });
        };
        write_atomic(&self.file, entry.as_bytes()).map_err(|e| failed("register", &e))
    }

    fn unregister(&self) -> Result<(), RawError> {
        match fs::remove_file(&self.file) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(failed("unregister", &e)),
            _ => Ok(()),
        }
    }
}

/// The service, and whether the switch is unavailable in this build. The paths are
/// read once, at the start: after an update of the package `/proc/self/exe` ends in
/// " (deleted)".
pub fn from_system() -> (Box<dyn LoginService>, bool) {
    let var = std::env::var_os;
    let appimage = var("APPIMAGE").map(PathBuf::from);
    let kind = bundle_type();
    let exe = packaged_exe(kind.clone(), std::env::current_exe().ok(), appimage)
        .and_then(|exe| exe.into_os_string().into_string().ok());
    let file = autostart::path(var("XDG_CONFIG_HOME"), var("HOME"));
    let unavailable = exe.is_none() || file.is_none();
    log::info!("{}", package_line(kind.as_ref(), !unavailable));
    let service = PlatformService {
        exe: exe.unwrap_or_default(),
        file: file.unwrap_or_default(),
    };
    (Box::new(service), unavailable)
}

/// There is no such page, and the panel draws no button for it.
pub fn open_login_items() {}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use gio::glib;

    use super::*;

    const EXE: &str = "/home/José da Silva/D'Angelo/Breathbar.AppImage";

    /// A folder of the test's own, removed at the end, also after a failed assert.
    struct TestFolder(PathBuf);

    impl TestFolder {
        fn new(name: &str) -> Self {
            let name = format!("bb-{name}-{}", std::process::id());
            TestFolder(std::env::temp_dir().join(name))
        }
        fn service(&self) -> PlatformService {
            let config = Some(self.0.join("config").into_os_string());
            PlatformService {
                exe: EXE.to_owned(),
                file: autostart::path(config, None).unwrap(),
            }
        }
    }

    impl Drop for TestFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// SPEC-0035 AC-3.
    #[test]
    fn round_trip() {
        let folder = TestFolder::new("autostart");
        let svc = folder.service();
        assert_eq!(svc.status(), 0);
        assert_eq!(svc.unregister(), Ok(()), "no folder yet");
        assert_eq!(svc.register(), Ok(()));
        assert_eq!(svc.status(), 1);
        // What KDE writes when somebody turns the entry off there.
        let text = fs::read_to_string(&svc.file).unwrap();
        fs::write(&svc.file, format!("{text}Hidden=true\n")).unwrap();
        assert_eq!(svc.status(), 0);
        assert_eq!(svc.register(), Ok(()));
        assert_eq!(svc.status(), 1, "the switch turns it on again");
        assert_eq!(svc.unregister(), Ok(()));
        assert_eq!(svc.status(), 0);
        assert_eq!(svc.unregister(), Ok(()), "a missing file is a success");
        // Nothing else stays in the folder that the desktop reads.
        let left = fs::read_dir(svc.file.parent().unwrap()).unwrap().count();
        assert_eq!(left, 0);
    }

    /// GNOME and others read the file with GLib: it must find the same program.
    #[test]
    fn glib_reads_the_same_program() {
        let keys = glib::KeyFile::new();
        let text = autostart::entry(EXE).unwrap();
        keys.load_from_data(&text, glib::KeyFileFlags::NONE)
            .unwrap();
        let value = |key| keys.string("Desktop Entry", key).unwrap();
        let argv = glib::shell_parse_argv(value("Exec")).unwrap();
        assert_eq!(argv, [EXE, "--login"].map(OsString::from));
        assert_eq!(value("TryExec"), EXE);
        assert_eq!(value("Type"), "Application");
        assert!(!keys.boolean("Desktop Entry", "Terminal").unwrap());
    }

    #[test]
    fn what_cannot_be_written_is_an_error() {
        let folder = TestFolder::new("autostart-error");
        let mut svc = folder.service();
        svc.exe = "/home/ana/50%/Breathbar.AppImage".to_owned();
        let code = |result: Result<(), RawError>| result.unwrap_err().code;
        assert_eq!(code(svc.register()), BAD_PATH);
        // A file where the folder should be. 20 is `ENOTDIR`.
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(folder.0.join("config"), "x").unwrap();
        let svc = folder.service();
        assert!(svc.register().is_err());
        assert_eq!(svc.status(), 0);
        assert_eq!(code(svc.unregister()), 20);
    }

    /// `cargo test` is no package, so no test and no `cargo run` writes our file.
    #[test]
    fn this_build_is_not_a_package() {
        assert!(from_system().1);
    }
}
