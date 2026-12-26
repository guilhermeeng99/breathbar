//! PURE: the autostart file that starts Breathbar with the session on Linux
//! (SPEC-0035 §3.2; the freedesktop.org specifications "Desktop Application
//! Autostart" and "Desktop Entry").

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::start::LOGIN_ARG;

/// The app's identifier: the name must stay the same in every version.
const FILE_NAME: &str = "io.github.guilhermeeng99.breathbar.desktop";

/// Our file, from `$XDG_CONFIG_HOME` and `$HOME`. The specification says that a
/// relative path is not valid and counts as unset; an empty one is relative too.
pub fn path(config_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let absolute = |value: OsString| Some(PathBuf::from(value)).filter(|path| path.has_root());
    config_home
        .and_then(absolute)
        .or_else(|| Some(home.and_then(absolute)?.join(".config")))
        .map(|config| config.join(Path::new("autostart")).join(FILE_NAME))
}

/// The text of the file; `None` for a path that it cannot hold. These characters
/// need two layers of escapes, or mean something else (`%`): not worth it for such
/// rare names. Spaces, accents and `'` are fine between double quotes.
pub fn entry(exe: &str) -> Option<String> {
    let special = |c: char| matches!(c, '"' | '`' | '$' | '\\' | '%') || c.is_control();
    if exe.contains(special) {
        return None;
    }
    // `TryExec`: when the program is gone, the desktop skips the entry and says nothing.
    Some(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Breathbar\n\
         Exec=\"{exe}\" {LOGIN_ARG}\n\
         TryExec={exe}\n\
         Icon=breathbar\n\
         Terminal=false\n"
    ))
}

/// 0 off, 1 on.
pub fn status(text: Option<&str>, exe: &str) -> isize {
    let Some(text) = text else { return 0 };
    let ours = value(text, "Exec")
        .and_then(|exec| exec.strip_prefix('"')?.split_once('"'))
        .is_some_and(|(program, _)| program == exe);
    // KDE turns an entry off with the first, older tools with the second.
    let turned_off = value(text, "Hidden") == Some("true")
        || value(text, "X-GNOME-Autostart-enabled") == Some("false");
    isize::from(ours && !turned_off)
}

/// The value of `key` in the group `[Desktop Entry]`; the last one counts, as in GLib.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut in_group = false;
    let mut found = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_group = line == "[Desktop Entry]";
        } else if in_group
            && let Some((name, value)) = line.split_once('=')
            && name.trim_end() == key
        {
            found = Some(value.trim_start());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = "/home/José da Silva/Applications/Breathbar.AppImage";

    fn os(text: &str) -> Option<OsString> {
        Some(OsString::from(text))
    }

    #[test]
    fn the_file_is_in_the_config_folder() {
        let file = |folder: &str| {
            Some(PathBuf::from(format!(
                "{folder}/autostart/io.github.guilhermeeng99.breathbar.desktop"
            )))
        };
        let home = || os("/home/jose");
        assert_eq!(path(None, home()), file("/home/jose/.config"));
        assert_eq!(path(os("/data/cfg"), home()), file("/data/cfg"));
        assert_eq!(path(os("/data/cfg"), None), file("/data/cfg"));
        for relative in ["", "cfg", "./cfg", "~/.config"] {
            assert_eq!(path(os(relative), home()), file("/home/jose/.config"));
            assert_eq!(path(os(relative), os(relative)), None, "{relative:?}");
        }
        assert_eq!(path(None, None), None);
    }

    #[test]
    fn what_is_written_reads_back_as_on() {
        let text = entry(EXE).unwrap();
        assert_eq!(
            text,
            "[Desktop Entry]\nType=Application\nName=Breathbar\n\
             Exec=\"/home/José da Silva/Applications/Breathbar.AppImage\" --login\n\
             TryExec=/home/José da Silva/Applications/Breathbar.AppImage\n\
             Icon=breathbar\nTerminal=false\n"
        );
        assert_eq!(status(Some(&text), EXE), 1);
        let apostrophe = "/home/ana/D'Angelo/Breathbar.AppImage";
        assert_eq!(status(entry(apostrophe).as_deref(), apostrophe), 1);
    }

    #[test]
    fn a_path_that_needs_escapes_is_refused() {
        for name in [
            "a\"b", "a`b", "a$b", "a\\b", "50%", "a\nb", "a\tb", "a\u{7f}",
        ] {
            assert_eq!(
                entry(&format!("/home/x/{name}/breathbar")),
                None,
                "{name:?}"
            );
        }
    }

    #[test]
    fn only_our_program_counts() {
        let text = entry(EXE).unwrap();
        assert_eq!(status(None, EXE), 0);
        assert_eq!(status(Some(""), EXE), 0);
        assert_eq!(status(Some(&text), "/usr/bin/breathbar"), 0);
        assert_eq!(status(Some(&text), &EXE.to_lowercase()), 0, "case counts");
        // The same line in another group, or as a comment, starts nothing.
        let elsewhere = text.replace("[Desktop Entry]", "[Desktop Action x]");
        assert_eq!(status(Some(&elsewhere), EXE), 0);
        let comment = text.replace("\nExec=", "\n#Exec=");
        assert_eq!(status(Some(&comment), EXE), 0);
    }

    #[test]
    fn a_desktop_can_turn_it_off() {
        let text = entry(EXE).unwrap();
        for (line, expected) in [
            ("Hidden=true", 0),
            ("Hidden = true", 0),
            ("Hidden=false", 1),
            ("X-GNOME-Autostart-enabled=false", 0),
            ("X-GNOME-Autostart-enabled=true", 1),
            ("X-KDE-autostart-after=panel", 1),
            ("\n[Desktop Action x]\nHidden=true", 1),
        ] {
            assert_eq!(
                status(Some(&format!("{text}{line}\n")), EXE),
                expected,
                "{line}"
            );
        }
        // Line endings of another editor.
        let edited = format!("{text}Hidden=true\n").replace('\n', "\r\n");
        assert_eq!(status(Some(&edited), EXE), 0);
        assert_eq!(status(Some(&text.replace('\n', "\r\n")), EXE), 1);
    }
}
