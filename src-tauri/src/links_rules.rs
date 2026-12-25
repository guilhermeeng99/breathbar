//! PURE: the environment of a program that Breathbar starts on Linux (SPEC-0034
//! §3.8). One started from an AppImage must not inherit its libraries.

use std::path::Path;

/// The variables to change: a new value, or `None` to unset it. `vars` is our
/// environment and `appdir` is `$APPDIR`.
// SPEC-0034 fills this. Empty: nothing changes.
#[allow(dead_code)]
pub fn clean_env(
    _vars: &[(String, String)],
    _appdir: Option<&Path>,
) -> Vec<(String, Option<String>)> {
    Vec::new()
}
