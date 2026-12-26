//! What opens at the start on Windows and Linux (SPEC-0033 §3.7).

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::Path;

/// The argument that the login entry gives (SPEC-0035): nothing opens then.
pub const LOGIN_ARG: &str = "--login";

/// Started by the login entry. The first argument is the program's name.
pub fn is_login_start(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().skip(1).any(|arg| arg == LOGIN_ARG)
}

/// The first run opens the panel, because Windows puts new icons where nobody
/// sees them; so does every start on a desktop that has no tray. `asked`: the
/// program was started once more in the meantime, which counts by itself.
pub fn opens_panel(login: bool, first_run: bool, tray: bool, asked: bool) -> bool {
    asked || (!login && (first_run || !tray))
}

/// Second starts of the program, as the first copy sees them. On Windows one can
/// come while the first still starts: calls of `setup` that wait for another
/// program (WebView2, the taskbar) let its message in. What the panel needs,
/// such as the sampler, may not exist yet, so the last step of the start opens it.
#[cfg_attr(target_os = "macos", allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub struct SecondStarts {
    start_is_over: bool,
    came_early: bool,
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
impl SecondStarts {
    pub const NEW: SecondStarts = SecondStarts {
        start_is_over: false,
        came_early: false,
    };

    /// One came. Returns whether the panel can open now.
    pub fn came(&mut self) -> bool {
        self.came_early |= !self.start_is_over;
        self.start_is_over
    }

    /// The last step of the start. Returns whether one came before it.
    pub fn end_of_start(&mut self) -> bool {
        self.start_is_over = true;
        self.came_early
    }
}

/// What a debug build opens at the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub enum Open {
    Panel,
    Settings,
}

/// `BREATHBAR_OPEN=panel|settings` in debug builds: CI takes a picture of it
/// (`scripts/check-start.sh`). Release builds ignore it.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn forced_open() -> Option<Open> {
    if !cfg!(debug_assertions) {
        return None;
    }
    match std::env::var("BREATHBAR_OPEN").ok()?.as_str() {
        "panel" => Some(Open::Panel),
        "settings" => Some(Open::Settings),
        other => {
            log::warn!("start: BREATHBAR_OPEN={other:?} ignored");
            None
        }
    }
}

/// A panel for a picture does not close when another window takes the focus.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn stays_open() -> bool {
    forced_open() == Some(Open::Panel)
}

/// The log line that explains most problems of a tray on Linux. Windows has no
/// session type and no bus.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn start_line(session: Option<&str>, backend: Option<&str>, bus: bool, tray: bool) -> String {
    let yes = |b: bool| if b { "yes" } else { "no" };
    let mut line = format!("start: {}", std::env::consts::OS);
    if !cfg!(target_os = "windows") {
        line += &format!(
            ", session {}, GDK_BACKEND {}, session bus {}",
            session.unwrap_or("unknown"),
            backend.unwrap_or("not set"),
            yes(bus)
        );
    }
    line + &format!(", tray {}", yes(tray))
}

/// Its presence means that the panel once opened by itself.
#[cfg_attr(target_os = "macos", allow(dead_code))]
const FIRST_RUN_FILE: &str = "first-run-done";

/// Whether this is the first run, in the folder of `local_state_dir`. `false`
/// on any failure, so a read-only folder does not open the panel every time.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn take_first_run(dir: &Path) -> bool {
    // On the very first run nothing may have made the folder yet.
    let created = std::fs::create_dir_all(dir).and_then(|()| {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(FIRST_RUN_FILE))
    });
    match created {
        Ok(_) => true,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
        Err(error) => {
            log::warn!("start: cannot note the first run: {error}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_argument_is_exact() {
        let login = |args: &[&str]| is_login_start(args.iter().map(|a| (*a).to_owned()));
        assert!(login(&["breathbar", LOGIN_ARG]));
        assert!(login(&["breathbar", "--x", LOGIN_ARG]));
        assert!(!login(&["breathbar"]));
        assert!(!login(&["breathbar", "--login=1", "login"]));
        assert!(!login(&[LOGIN_ARG]), "the program's name is no argument");
        assert!(!login(&[]));
    }

    #[test]
    fn when_the_panel_opens() {
        for (login, first_run, tray, opens) in [
            (false, false, true, false),
            (false, true, true, true),
            (false, false, false, true),
            (false, true, false, true),
            (true, true, true, false),
            (true, false, false, false),
            (true, true, false, false),
        ] {
            let got = opens_panel(login, first_run, tray, false);
            assert_eq!(got, opens, "{login} {first_run} {tray}");
            // A second start that came too early is not lost.
            assert!(opens_panel(login, first_run, tray, true));
        }
    }

    /// Opened in the middle of the start, the panel would show numbers that the
    /// sampler does not refresh: nobody would have told it.
    #[test]
    fn a_second_start_waits_for_the_end_of_the_first() {
        let mut starts = SecondStarts::NEW;
        assert!(!starts.came());
        assert!(!starts.came());
        assert!(starts.end_of_start(), "the start opens the panel");
        assert!(starts.came(), "from now on it opens at once");

        let mut starts = SecondStarts::NEW;
        assert!(!starts.end_of_start(), "nobody asked");
        assert!(starts.came());
    }

    #[test]
    fn the_start_line_names_what_is_missing() {
        let line = start_line(Some("wayland"), Some("x11,wayland"), true, false);
        let bare = start_line(None, None, false, true);
        if cfg!(target_os = "windows") {
            assert_eq!(line, "start: windows, tray no");
            assert_eq!(bare, "start: windows, tray yes");
        } else {
            let start = format!("start: {}, session ", std::env::consts::OS);
            let rest = "wayland, GDK_BACKEND x11,wayland, session bus yes, tray no";
            assert_eq!(line, format!("{start}{rest}"));
            let rest = "unknown, GDK_BACKEND not set, session bus no, tray yes";
            assert_eq!(bare, format!("{start}{rest}"));
        }
    }

    /// A folder of its own under the system's temporary one, removed at the end.
    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("breathbar-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_first_run_is_reported_once() {
        let temp = TempDir::new("first-run");
        let dir = temp.0.join("not").join("there").join("yet");
        assert!(take_first_run(&dir));
        assert!(!take_first_run(&dir));
        let file = dir.join(FIRST_RUN_FILE);
        assert_eq!(std::fs::metadata(&file).map(|m| m.len()).ok(), Some(0));
        // Somebody removed the app's data: a first run again.
        std::fs::remove_file(&file).unwrap();
        assert!(take_first_run(&dir));
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_no_first_run() {
        let temp = TempDir::new("no-first-run");
        std::fs::create_dir_all(&temp.0).unwrap();
        // A file where the folder should be fails on every system.
        let file = temp.0.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(!take_first_run(&file));
        assert!(!take_first_run(&file.join("below")));
    }
}
