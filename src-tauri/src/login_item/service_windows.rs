//! The `Run` key of the user on Windows (SPEC-0035 §3.2): the thin calls behind the
//! switch. The rules are in `run_key.rs`. Everything is below `HKEY_CURRENT_USER`,
//! which needs no administrator.

use std::fmt::Display;

use tauri::utils::platform::bundle_type;
use windows_registry::{CURRENT_USER, Key, Result as RegistryResult};

use crate::login_item::service::LoginService;
use crate::login_item::{RawError, package_line, packaged_exe, run_key};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager and the Settings app keep what they turned off. We only read it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// `productName`: the uninstaller deletes the `Run` value with this name.
const VALUE: &str = "Breathbar";

/// `ERROR_FILE_NOT_FOUND` as an HRESULT: a missing key and a missing value.
const NOT_FOUND: i32 = 0x8007_0002_u32 as i32;
/// `ERROR_FILENAME_EXCED_RANGE`, ours: the path does not fit in the value.
const BAD_PATH: isize = 206;

/// The two keys and the name are fields, so that a test can use its own.
pub struct PlatformService {
    exe: String,
    run: String,
    approved: String,
    name: String,
}

impl PlatformService {
    fn new(exe: String) -> Self {
        PlatformService {
            exe,
            run: RUN.to_owned(),
            approved: APPROVED.to_owned(),
            name: VALUE.to_owned(),
        }
    }
}

/// A value below `path`; `None` when it is missing. Another error is logged and
/// counts as missing too.
fn read<T>(path: &str, get: impl Fn(&Key) -> RegistryResult<T>) -> Option<T> {
    match CURRENT_USER.open(path).and_then(|key| get(&key)) {
        Ok(value) => Some(value),
        Err(e) if e.code().0 == NOT_FOUND => None,
        Err(e) => {
            log::error!("login item: could not read the registry ({e})");
            None
        }
    }
}

fn failed(op: &str, code: i32, error: &dyn Display) -> RawError {
    log::error!("login item: {op} failed ({error})");
    RawError {
        sm_domain: false,
        code: code as isize,
    }
}

impl LoginService for PlatformService {
    fn status(&self) -> isize {
        let run = read(&self.run, |key| key.get_string(&self.name));
        let approved = read(&self.approved, |key| key.get_bytes(&self.name));
        run_key::status(run.as_deref(), approved.as_deref(), &self.exe)
    }

    fn register(&self) -> Result<(), RawError> {
        let Some(command) = run_key::command(&self.exe) else {
            log::error!("login item: the program's path does not fit in a Run value");
            return Err(RawError {
                sm_domain: false,
                code: BAD_PATH,
            });
        };
        CURRENT_USER
            .create(&self.run)
            .and_then(|key| key.set_string(&self.name, &command))
            .map_err(|e| failed("register", e.code().0, &e))
    }

    fn unregister(&self) -> Result<(), RawError> {
        let mut options = CURRENT_USER.options();
        let removed = options
            .write()
            .open(&self.run)
            .and_then(|key| key.remove_value(&self.name));
        match removed {
            Err(e) if e.code().0 != NOT_FOUND => Err(failed("unregister", e.code().0, &e)),
            _ => Ok(()),
        }
    }
}

/// The service, and whether the switch is unavailable in this build. The path is
/// read once, at the start.
pub fn from_system() -> (Box<dyn LoginService>, bool) {
    let kind = bundle_type();
    let exe = packaged_exe(kind.clone(), std::env::current_exe().ok(), None)
        .and_then(|exe| exe.into_os_string().into_string().ok());
    let unavailable = exe.is_none();
    log::info!("{}", package_line(kind.as_ref(), !unavailable));
    let service = PlatformService::new(exe.unwrap_or_default());
    (Box::new(service), unavailable)
}

/// The Startup page of the Settings app. Runs on the thread of `on_main_sync`.
pub fn open_login_items() {
    if !crate::links::open_url("ms-settings:startupapps") {
        log::error!("login item: could not open the Startup page");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\José da Silva\AppData\Local\Breathbar\breathbar.exe";

    /// A key of the test's own, removed at the end, also after a failed assert.
    struct TestKey(String);

    impl Drop for TestKey {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.0);
        }
    }

    /// SPEC-0035 AC-3.
    #[test]
    fn round_trip() {
        let own = TestKey(format!(r"Software\Breathbar-test-{}", std::process::id()));
        let svc = PlatformService {
            run: format!(r"{}\Run", own.0),
            approved: format!(r"{}\Approved", own.0),
            ..PlatformService::new(EXE.to_owned())
        };
        assert_eq!(svc.status(), 0, "no key yet");
        assert_eq!(svc.unregister(), Ok(()), "no key yet");
        assert_eq!(svc.register(), Ok(()));
        assert_eq!(svc.status(), 1);
        let written = CURRENT_USER
            .open(&svc.run)
            .unwrap()
            .get_value(VALUE)
            .unwrap();
        assert_eq!(written.ty(), windows_registry::Type::String);
        // What Task Manager writes for "Disabled".
        let off = [3, 0, 0, 0, 0x9c, 0x1f, 0x55, 0x3e, 0x11, 0x76, 0xdc, 0x01];
        let theirs = CURRENT_USER.create(&svc.approved).unwrap();
        let set = |bytes: &[u8]| {
            let binary = windows_registry::Type::Bytes;
            theirs.set_bytes(VALUE, binary, bytes).unwrap();
        };
        set(&off);
        assert_eq!(svc.status(), 2);
        assert_eq!(svc.register(), Ok(()));
        assert_eq!(svc.status(), 2, "the choice made in Windows stays");
        assert_eq!(theirs.get_bytes(VALUE).unwrap(), off);
        set(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(svc.status(), 1);
        // Another type than we write counts as missing.
        let run = CURRENT_USER.create(&svc.run).unwrap();
        run.set_u32(VALUE, 1).unwrap();
        assert_eq!(svc.status(), 0);
        assert_eq!(svc.register(), Ok(()));
        assert_eq!(svc.status(), 1);
        assert_eq!(svc.unregister(), Ok(()));
        assert_eq!(svc.status(), 0);
        assert_eq!(svc.unregister(), Ok(()), "a missing value is a success");
    }

    #[test]
    fn a_path_that_does_not_fit_is_an_error() {
        let svc = PlatformService::new(format!(r"C:\{}.exe", "x".repeat(300)));
        let error = RawError {
            sm_domain: false,
            code: BAD_PATH,
        };
        assert_eq!(svc.register(), Err(error));
    }

    /// `cargo test` is no package, so no test and no `cargo run` writes our value.
    #[test]
    fn this_build_is_not_a_package() {
        assert!(from_system().1);
    }
}

/// The real `Run` key, with a name of our own, and `reg.exe` as the second source.
#[cfg(test)]
mod live_ci {
    use super::*;

    fn reg(args: &[&str]) -> (bool, String) {
        let out = std::process::Command::new("reg.exe").args(args).output();
        let out = out.expect("reg.exe");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        (out.status.success(), text)
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn the_real_run_key() {
        let svc = PlatformService {
            name: format!("Breathbar test {}", std::process::id()),
            ..PlatformService::new(r"C:\Breathbar test\breathbar.exe".to_owned())
        };
        let key = format!(r"HKCU\{RUN}");
        let query = || reg(&["query", &key, "/v", &svc.name]);
        assert_eq!(svc.status(), 0);
        assert_eq!(svc.register(), Ok(()));
        let (found, text) = query();
        let status = svc.status();
        // Before the asserts, so that a failure leaves nothing behind.
        assert_eq!(svc.unregister(), Ok(()));
        println!("login item: reg.exe says\n{text}");
        assert!(found);
        assert!(text.contains("REG_SZ"), "{text}");
        let command = r#""C:\Breathbar test\breathbar.exe" --login"#;
        assert!(text.contains(command), "{text}");
        assert_eq!(status, 1);
        assert_eq!(svc.status(), 0);
        assert!(!query().0, "the value is gone");
        let approved = reg(&["query", &format!(r"HKCU\{APPROVED}")]);
        println!("login item: StartupApproved exists: {}", approved.0);
        assert!(!approved.1.contains(&svc.name), "never written");
    }
}
