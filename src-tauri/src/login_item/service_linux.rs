//! The autostart file of the user on Linux (SPEC-0035 §3.2): the thin calls behind the
//! switch. The rules are in `autostart.rs`.

use crate::login_item::RawError;
use crate::login_item::service::LoginService;

/// Not an error of the system: nothing was tried.
const NOT_SUPPORTED: RawError = RawError {
    sm_domain: false,
    code: 95,
};

// SPEC-0035 fills this: the program and the path of the file.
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

/// There is no such page, and the panel draws no button for it.
pub fn open_login_items() {}
