//! PURE: the autostart file that starts Breathbar with the session on Linux
//! (SPEC-0035 §3.2).

use std::ffi::OsString;
use std::path::PathBuf;

/// Our file, from `$XDG_CONFIG_HOME` and `$HOME`.
// SPEC-0035 fills this.
#[allow(dead_code)]
pub fn path(_config_home: Option<OsString>, _home: Option<OsString>) -> Option<PathBuf> {
    None
}

/// The text of the file; `None` for a path that it cannot hold.
// SPEC-0035 fills this.
#[allow(dead_code)]
pub fn entry(_exe: &str) -> Option<String> {
    None
}

/// 0 off, 1 on.
// SPEC-0035 fills this.
#[allow(dead_code)]
pub fn status(_text: Option<&str>, _exe: &str) -> isize {
    0
}
