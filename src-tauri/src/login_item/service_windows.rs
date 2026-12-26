//! The `Run` key of the user on Windows (SPEC-0035 §3.2): the thin calls behind the
//! switch. The rules are in `run_key.rs`.

use crate::login_item::RawError;
use crate::login_item::service::LoginService;

/// Not an error of the system: nothing was tried.
const NOT_SUPPORTED: RawError = RawError {
    sm_domain: false,
    code: 50,
};

// SPEC-0035 fills this: the program and the name of the value.
pub struct PlatformService;

impl LoginService for PlatformService {
    fn status(&self) -> isize {
        0
    }

    fn register(&self) -> Result<(), RawError> {
        Err(NOT_SUPPORTED)
    }

    fn unregister(&self) -> Result<(), RawError> {
        Err(NOT_SUPPORTED)
    }
}

/// The service, and whether the switch is unavailable in this build.
// SPEC-0035 fills this: `packaged_exe`.
pub fn from_system() -> (Box<dyn LoginService>, bool) {
    (Box::new(PlatformService), true)
}

/// The Startup page of the Settings app.
// SPEC-0035 fills this: `links::open_url`.
pub fn open_login_items() {}
