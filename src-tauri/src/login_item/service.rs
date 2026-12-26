//! The service behind the switch (SPEC-0016 §3.3): the real
//! `SMAppService.mainAppService`, and a debug-only in-memory fake so screen
//! checks never touch the user's Login Items.

#[cfg(target_os = "macos")]
use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2_foundation::{NSBundle, NSError, NSString, ns_string};
#[cfg(target_os = "macos")]
use objc2_service_management::{SMAppService, SMAppServiceErrorDomain};

#[cfg(target_os = "macos")]
use super::BundleInfo;
use super::RawError;

#[cfg(not(target_os = "macos"))]
#[cfg_attr(target_os = "windows", path = "service_windows.rs")]
#[cfg_attr(target_os = "linux", path = "service_linux.rs")]
mod platform;
#[cfg(not(target_os = "macos"))]
pub use platform::open_login_items;

pub trait LoginService: Send + Sync {
    /// The raw `SMAppServiceStatus`.
    fn status(&self) -> isize;
    fn register(&self) -> Result<(), RawError>;
    fn unregister(&self) -> Result<(), RawError>;
}

/// The real service. The calls are synchronous XPC with no main-actor
/// annotation: they run on the command's thread-pool thread.
#[cfg(target_os = "macos")]
pub struct SmAppService;

#[cfg(target_os = "macos")]
fn raw_error(op: &str, err: &NSError) -> RawError {
    // SAFETY: an immutable `NSString` static exported by ServiceManagement.
    let sm_domain = err
        .domain()
        .isEqualToString(unsafe { SMAppServiceErrorDomain });
    let raw = RawError {
        sm_domain,
        code: err.code(),
    };
    log::error!(
        "login item: {op} failed (domain={}, code={})",
        err.domain(),
        raw.code
    );
    raw
}

#[cfg(target_os = "macos")]
impl LoginService for SmAppService {
    fn status(&self) -> isize {
        // SAFETY: class methods with no arguments; no main-thread requirement.
        unsafe { SMAppService::mainAppService().status() }.0
    }

    fn register(&self) -> Result<(), RawError> {
        // SAFETY: as `status`; the error is returned, not thrown.
        unsafe { SMAppService::mainAppService().registerAndReturnError() }
            .map_err(|e| raw_error("register", &e))
    }

    fn unregister(&self) -> Result<(), RawError> {
        // SAFETY: as `register`.
        unsafe { SMAppService::mainAppService().unregisterAndReturnError() }
            .map_err(|e| raw_error("unregister", &e))
    }
}

/// `SMAppService.openSystemSettingsLoginItems()`. Called from the button only.
#[cfg(target_os = "macos")]
pub fn open_login_items() {
    // SAFETY: a class method with no arguments; called on the main thread.
    unsafe { SMAppService::openSystemSettingsLoginItems() };
}

/// The running bundle (`NSBundle.mainBundle`).
#[cfg(target_os = "macos")]
pub struct MainBundle(Retained<NSBundle>);

#[cfg(target_os = "macos")]
impl MainBundle {
    pub fn current() -> Self {
        MainBundle(NSBundle::mainBundle())
    }
}

#[cfg(target_os = "macos")]
impl BundleInfo for MainBundle {
    fn path(&self) -> String {
        self.0.bundlePath().to_string()
    }

    fn info_plist_id(&self) -> Option<String> {
        let value = self
            .0
            .objectForInfoDictionaryKey(ns_string!("CFBundleIdentifier"))?;
        value.downcast::<NSString>().ok().map(|s| s.to_string())
    }

    fn bundle_identifier(&self) -> Option<String> {
        self.0.bundleIdentifier().map(|s| s.to_string())
    }
}

/// `BREATHBAR_LOGIN_ITEM` modes (debug builds only).
#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FakeMode {
    Off,
    On,
    /// Register keeps status 2 (`RequiresApproval`).
    Approval,
    /// Not an installed bundle: no call is made.
    Unavailable,
    /// Register and unregister fail with `SMAppServiceErrorDomain` code 1.
    Fail,
}

#[cfg(debug_assertions)]
impl FakeMode {
    pub fn parse(value: &str) -> Option<FakeMode> {
        Some(match value {
            "off" => FakeMode::Off,
            "on" => FakeMode::On,
            "approval" => FakeMode::Approval,
            "unavailable" => FakeMode::Unavailable,
            "fail" => FakeMode::Fail,
            _ => return None,
        })
    }
}

/// An in-memory service. Off starts at 3 (`NotFound`), as a real
/// never-registered app does.
#[cfg(debug_assertions)]
pub struct FakeService {
    status: std::sync::Mutex<isize>,
    mode: FakeMode,
}

#[cfg(debug_assertions)]
impl FakeService {
    pub fn new(mode: FakeMode) -> Self {
        let status = match mode {
            FakeMode::On => 1,
            FakeMode::Approval | FakeMode::Off | FakeMode::Unavailable | FakeMode::Fail => 3,
        };
        FakeService {
            status: std::sync::Mutex::new(status),
            mode,
        }
    }

    fn set(&self, value: isize) {
        *self.status.lock().unwrap_or_else(|p| p.into_inner()) = value;
    }
}

#[cfg(debug_assertions)]
const FAKE_FAILURE: RawError = RawError {
    sm_domain: true,
    code: 1,
};

#[cfg(debug_assertions)]
impl LoginService for FakeService {
    fn status(&self) -> isize {
        *self.status.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn register(&self) -> Result<(), RawError> {
        let status = match self.mode {
            FakeMode::Fail => return Err(FAKE_FAILURE),
            FakeMode::Approval => 2,
            _ => 1,
        };
        self.set(status);
        Ok(())
    }

    fn unregister(&self) -> Result<(), RawError> {
        if self.mode == FakeMode::Fail {
            return Err(FAKE_FAILURE);
        }
        self.set(0);
        Ok(())
    }
}

/// The service for this run and whether a fake forces "unavailable". Debug
/// builds honour `BREATHBAR_LOGIN_ITEM`; release builds always use the real one.
pub fn from_env() -> (Box<dyn LoginService>, bool) {
    #[cfg(debug_assertions)]
    if let Ok(value) = std::env::var("BREATHBAR_LOGIN_ITEM") {
        match FakeMode::parse(&value) {
            Some(mode) => {
                log::info!("login item: fake service ({value})");
                return (
                    Box::new(FakeService::new(mode)),
                    mode == FakeMode::Unavailable,
                );
            }
            None => log::error!(
                "login item: BREATHBAR_LOGIN_ITEM ignored (expected off|on|approval|unavailable|fail)"
            ),
        }
    }
    #[cfg(target_os = "macos")]
    {
        (Box::new(SmAppService), false)
    }
    #[cfg(not(target_os = "macos"))]
    platform::from_system()
}
