//! What opens at the start on Windows and Linux (SPEC-0033 §3.7).

use std::path::Path;

/// The argument that the login entry gives (SPEC-0035): nothing opens then.
pub const LOGIN_ARG: &str = "--login";

/// Started by the login entry. The first argument is the program's name.
pub fn is_login_start(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().skip(1).any(|arg| arg == LOGIN_ARG)
}

/// The first run opens the panel, because Windows puts new icons where nobody
/// sees them; so does every start on a desktop that has no tray.
pub fn opens_panel(login: bool, first_run: bool, tray: bool) -> bool {
    !login && (first_run || !tray)
}

/// Whether this is the first run, in the folder of `local_state_dir`. `false`
/// on any failure, so a read-only folder does not open the panel every time.
// SPEC-0033 fills this: creates the empty file `first-run-done`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn take_first_run(_dir: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_start_needs_the_exact_argument() {
        let login = |args: &[&str]| is_login_start(args.iter().map(|a| (*a).to_owned()));
        assert!(login(&["breathbar", LOGIN_ARG]));
        assert!(login(&["breathbar", "--x", LOGIN_ARG]));
        assert!(!login(&["breathbar"]));
        assert!(!login(&["breathbar", "--login=1", "login"]));
        assert!(!login(&[LOGIN_ARG]), "the program's name is no argument");
        assert!(!login(&[]));
    }

    #[test]
    fn opens_on_the_first_run_or_without_a_tray() {
        for (login, first_run, tray, opens) in [
            (false, false, true, false),
            (false, true, true, true),
            (false, false, false, true),
            (false, true, false, true),
            (true, true, true, false),
            (true, false, false, false),
            (true, true, false, false),
        ] {
            let got = opens_panel(login, first_run, tray);
            assert_eq!(got, opens, "{login} {first_run} {tray}");
        }
    }
}
