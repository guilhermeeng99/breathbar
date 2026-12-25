//! SPEC-0016 AC-1–AC-3.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::apply::LoginItemState;
use super::service::LoginService;
use super::*;

const ID: &str = "io.github.guilhermeeng99.breathbar";

// --- AC-1 ---

#[test]
fn status_mapping() {
    assert_eq!(map_status(0), LoginState::Off);
    assert_eq!(map_status(3), LoginState::Off);
    assert_eq!(map_status(1), LoginState::On);
    assert_eq!(map_status(2), LoginState::NeedsApproval);
    assert_eq!(map_status(7), LoginState::Off);
}

#[test]
fn when_to_call() {
    use LoginState::*;
    assert!(!needs_call(true, On));
    assert!(needs_call(true, Off));
    assert!(needs_call(true, NeedsApproval));
    // Regression: unregistering an unregistered main app fails with code 1.
    assert!(!needs_call(false, Off));
    assert!(needs_call(false, On));
    assert!(needs_call(false, NeedsApproval));
}

// --- AC-2 ---

const fn sm(code: isize) -> Option<RawError> {
    Some(RawError {
        sm_domain: true,
        code,
    })
}

#[test]
fn classify_every_row() {
    use LoginItemError::*;
    use LoginState::*;
    // on, any error, after On / NeedsApproval.
    for err in [None, sm(1), sm(3), sm(11)] {
        assert_eq!(classify(true, err, On), Ok(On));
        assert_eq!(classify(true, err, NeedsApproval), Ok(NeedsApproval));
    }
    // on, no error or AlreadyRegistered, still off.
    assert_eq!(classify(true, None, Off), Err(Failed));
    assert_eq!(classify(true, sm(12), Off), Err(Failed));
    // Signature only in the SMAppService domain.
    assert_eq!(classify(true, sm(3), Off), Err(Signature));
    assert_eq!(classify(false, sm(3), On), Err(Signature));
    let other_domain = Some(RawError {
        sm_domain: false,
        code: 3,
    });
    assert_eq!(classify(true, other_domain, Off), Err(Failed));
    assert_eq!(classify(true, sm(1), Off), Err(Failed));
    assert_eq!(classify(false, sm(1), On), Err(Failed));
    assert_eq!(classify(false, sm(1), NeedsApproval), Err(Failed));
    // off.
    for err in [None, sm(1), sm(3)] {
        assert_eq!(classify(false, err, Off), Ok(Off));
    }
    assert_eq!(classify(false, None, On), Ok(On));
    assert_eq!(classify(false, None, NeedsApproval), Ok(NeedsApproval));
}

#[test]
fn availability_cases() {
    assert!(is_available("/x/Breathbar.app", Some(ID), ID));
    assert!(!is_available("/x/target/debug", Some(ID), ID));
    assert!(!is_available(
        "/x/Breathbar.app",
        Some("com.apple.Terminal"),
        ID
    ));
    assert!(!is_available("/x/Breathbar.app", None, ID));
}

struct FakeBundle {
    path: &'static str,
    plist: Option<&'static str>,
    swizzled: Option<&'static str>,
}

impl BundleInfo for FakeBundle {
    fn path(&self) -> String {
        self.path.to_owned()
    }
    fn info_plist_id(&self) -> Option<String> {
        self.plist.map(str::to_owned)
    }
    fn bundle_identifier(&self) -> Option<String> {
        self.swizzled.map(str::to_owned)
    }
}

#[test]
fn availability_reads_the_info_plist_not_bundle_identifier() {
    // As after a failed SPEC-0015 `set_application`.
    let swizzled = FakeBundle {
        path: "/Applications/Breathbar.app",
        plist: Some(ID),
        swizzled: Some("com.apple.Terminal"),
    };
    assert!(availability(&swizzled, ID));
    let dev = FakeBundle {
        path: "/repo/src-tauri/target/debug",
        plist: None,
        swizzled: None,
    };
    assert!(!availability(&dev, ID));
}

#[test]
fn bundle_identifier_is_only_called_in_the_seam() {
    let needle = concat!("bundleIdentifier", "(");
    for (name, text) in [
        ("mod.rs", include_str!("mod.rs")),
        ("apply.rs", include_str!("apply.rs")),
        ("../lib.rs", include_str!("../lib.rs")),
    ] {
        assert!(
            !text.contains(needle),
            "{name} reads the swizzlable bundle id"
        );
    }
    assert_eq!(include_str!("service.rs").matches(needle).count(), 1);
}

#[test]
fn states_and_errors_serialise_as_camel_case() {
    fn json(v: impl serde::Serialize) -> String {
        serde_json::to_string(&v).unwrap()
    }
    assert_eq!(json(LoginState::On), "\"on\"");
    assert_eq!(json(LoginState::Off), "\"off\"");
    assert_eq!(json(LoginState::NeedsApproval), "\"needsApproval\"");
    assert_eq!(json(LoginState::Unavailable), "\"unavailable\"");
    assert_eq!(json(LoginItemError::Signature), "\"signature\"");
    assert_eq!(json(LoginItemError::Failed), "\"failed\"");
    assert_eq!(json(LoginItemError::Unavailable), "\"unavailable\"");
}

// --- AC-3 ---

/// A counting service: `statuses` are returned in order (the last repeats);
/// a successful register/unregister sets the status to `on_call`, if any.
struct Counting {
    statuses: Mutex<Vec<isize>>,
    on_call: Option<isize>,
    fail: Option<RawError>,
    registers: AtomicUsize,
    unregisters: AtomicUsize,
}

impl Counting {
    fn new(status: isize) -> Self {
        Counting {
            statuses: Mutex::new(vec![status]),
            on_call: None,
            fail: None,
            registers: AtomicUsize::new(0),
            unregisters: AtomicUsize::new(0),
        }
    }
    fn calls(&self) -> (usize, usize) {
        (
            self.registers.load(Ordering::SeqCst),
            self.unregisters.load(Ordering::SeqCst),
        )
    }
    fn call(&self) -> Result<(), RawError> {
        if let Some(e) = self.fail {
            return Err(e);
        }
        if let Some(s) = self.on_call {
            *self.statuses.lock().unwrap() = vec![s];
        }
        Ok(())
    }
}

impl LoginService for Counting {
    fn status(&self) -> isize {
        let mut s = self.statuses.lock().unwrap();
        if s.len() > 1 { s.remove(0) } else { s[0] }
    }
    fn register(&self) -> Result<(), RawError> {
        self.registers.fetch_add(1, Ordering::SeqCst);
        self.call()
    }
    fn unregister(&self) -> Result<(), RawError> {
        self.unregisters.fetch_add(1, Ordering::SeqCst);
        self.call()
    }
}

impl LoginService for std::sync::Arc<Counting> {
    fn status(&self) -> isize {
        self.as_ref().status()
    }
    fn register(&self) -> Result<(), RawError> {
        self.as_ref().register()
    }
    fn unregister(&self) -> Result<(), RawError> {
        self.as_ref().unregister()
    }
}

fn state(svc: Counting) -> (std::sync::Arc<Counting>, LoginItemState) {
    let svc = std::sync::Arc::new(svc);
    let state = LoginItemState::new(Box::new(svc.clone()), true, Duration::ZERO);
    (svc, state)
}

fn run(
    state: &LoginItemState,
    enabled: bool,
) -> (Result<LoginState, LoginItemError>, Vec<LoginState>) {
    let mut events = vec![];
    let result = state.set(enabled, |s| events.push(s));
    (result, events)
}

#[test]
fn enable_from_off_registers_once_and_emits() {
    let (svc, st) = state(Counting {
        on_call: Some(1),
        ..Counting::new(3)
    });
    assert_eq!(run(&st, true), (Ok(LoginState::On), vec![LoginState::On]));
    assert_eq!(svc.calls(), (1, 0));
    // Enable when on: no call, no event.
    assert_eq!(run(&st, true), (Ok(LoginState::On), vec![]));
    assert_eq!(svc.calls(), (1, 0));
}

#[test]
fn disable_from_not_found_calls_nothing() {
    let (svc, st) = state(Counting::new(3));
    assert_eq!(run(&st, false), (Ok(LoginState::Off), vec![]));
    assert_eq!(svc.calls(), (0, 0));
}

#[test]
fn a_failing_register_is_failed_and_emits_the_reread_state() {
    let (svc, st) = state(Counting {
        fail: sm(1),
        ..Counting::new(3)
    });
    assert_eq!(
        run(&st, true),
        (Err(LoginItemError::Failed), vec![LoginState::Off])
    );
    assert_eq!(svc.calls(), (1, 0));
}

#[test]
fn register_ok_but_still_not_found_rereads_then_fails() {
    // before, after, re-read: all 3.
    let (svc, st) = state(Counting::new(3));
    assert_eq!(
        run(&st, true),
        (Err(LoginItemError::Failed), vec![LoginState::Off])
    );
    assert_eq!(svc.calls(), (1, 0));
}

#[test]
fn register_ok_and_on_at_the_second_read() {
    // before 3, after 3, re-read 1.
    let (_svc, st) = state(Counting {
        statuses: Mutex::new(vec![3, 3, 1]),
        ..Counting::new(3)
    });
    assert_eq!(run(&st, true), (Ok(LoginState::On), vec![LoginState::On]));
}

#[test]
fn unavailable_makes_no_call() {
    let svc = std::sync::Arc::new(Counting::new(3));
    let st = LoginItemState::new(Box::new(svc.clone()), false, Duration::ZERO);
    assert_eq!(st.get(), LoginState::Unavailable);
    assert_eq!(run(&st, true), (Err(LoginItemError::Unavailable), vec![]));
    assert_eq!(svc.calls(), (0, 0));
}

#[test]
fn the_launch_path_registers_nothing() {
    let svc = std::sync::Arc::new(Counting::new(3));
    let bundle = FakeBundle {
        path: "/Applications/Breathbar.app",
        plist: Some(ID),
        swizzled: Some(ID),
    };
    let st = LoginItemState::launch(&bundle, ID, Box::new(svc.clone()), false);
    assert_eq!(st.get(), LoginState::Off);
    assert_eq!(svc.calls(), (0, 0));
}

#[cfg(debug_assertions)]
#[test]
fn the_debug_fake_modes() {
    use super::service::{FakeMode, FakeService};
    let fake = |m| LoginItemState::new(Box::new(FakeService::new(m)), true, Duration::ZERO);
    let off = fake(FakeMode::Off);
    assert_eq!(off.get(), LoginState::Off);
    assert_eq!(run(&off, true).0, Ok(LoginState::On));
    assert_eq!(run(&off, false).0, Ok(LoginState::Off));
    assert_eq!(
        run(&fake(FakeMode::Approval), true).0,
        Ok(LoginState::NeedsApproval)
    );
    assert_eq!(
        run(&fake(FakeMode::Fail), true).0,
        Err(LoginItemError::Failed)
    );
    assert_eq!(fake(FakeMode::On).get(), LoginState::On);
    assert_eq!(FakeMode::parse("unavailable"), Some(FakeMode::Unavailable));
    assert_eq!(FakeMode::parse("yes"), None);
}

// --- SPEC-0035 AC-2 ---

#[test]
fn packaged_exe_cases() {
    let exe = || Some(PathBuf::from("/usr/bin/breathbar"));
    let image = || Some(PathBuf::from("/home/ana/Applications/Breathbar.AppImage"));
    let of = |kind| packaged_exe(Some(kind), exe(), image());
    assert_eq!(of(BundleType::Nsis), exe());
    assert_eq!(of(BundleType::Deb), exe());
    assert_eq!(of(BundleType::AppImage), image());
    for kind in [
        BundleType::Rpm,
        BundleType::Pacman,
        BundleType::Msi,
        BundleType::App,
        BundleType::Dmg,
    ] {
        assert_eq!(of(kind.clone()), None, "{kind:?}");
    }
    // `cargo run`, `--no-bundle`: no package, also with a leftover `$APPIMAGE`.
    assert_eq!(packaged_exe(None, exe(), image()), None);
    let appimage = |file: Option<&str>| {
        packaged_exe(Some(BundleType::AppImage), exe(), file.map(PathBuf::from))
    };
    for file in [None, Some(""), Some("Breathbar.AppImage"), Some("./x")] {
        assert_eq!(appimage(file), None, "{file:?}");
    }
    assert_eq!(packaged_exe(Some(BundleType::Deb), None, image()), None);
}

/// The checks of the packages wait for these words.
#[test]
fn the_log_names_the_package() {
    let line = |kind: BundleType| package_line(Some(&kind), true);
    let windows = include_str!("../../../scripts/preview/smoke-windows.ps1");
    assert!(windows.contains(&line(BundleType::Nsis)));
    let linux = include_str!("../../../scripts/preview/smoke-linux.sh");
    for (kind, name) in [(BundleType::Deb, "Deb"), (BundleType::AppImage, "AppImage")] {
        assert_eq!(line(kind), format!("login item: package {name}, available"));
    }
    assert!(linux.contains("login item: package $kind, available"));
    let none = package_line(None, false);
    assert_eq!(none, "login item: package none, unavailable");
}

/// SPEC-0035 §3.2: the uninstaller deletes the `Run` value named like the
/// product, and the autostart file carries the identifier.
#[test]
fn the_entries_carry_the_names_of_the_configuration() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    let windows = include_str!("service_windows.rs");
    let name = conf["productName"].as_str().unwrap();
    assert!(windows.contains(&format!("const VALUE: &str = \"{name}\";")));
    let file = autostart::path(None, Some("/home/ana".into())).unwrap();
    let id = conf["identifier"].as_str().unwrap();
    assert_eq!(file.file_name().unwrap(), format!("{id}.desktop").as_str());
}

/// SPEC-0035 AC-3: what Task Manager decided is read, never written. Read from
/// the source, so that a Mac sees it too.
#[test]
fn the_windows_code_never_writes_startup_approved() {
    let code = include_str!("service_windows.rs");
    let code = code.split("#[cfg(test)]").next().unwrap();
    // Where the lines break does not matter.
    let code: String = code.split_whitespace().collect();
    let count = |needle: &str| code.matches(needle).count();
    assert_eq!(count(r"StartupApproved\Run"), 1, "one constant");
    assert_eq!(count("APPROVED"), 2, "the constant and its field");
    assert_eq!(count("self.approved"), 1);
    assert_eq!(
        count("read(&self.approved,|key|key.get_bytes(&self.name))"),
        1
    );
    // `Key::open` asks for read access only.
    assert_eq!(count("matchCURRENT_USER.open(path)"), 1);
}
