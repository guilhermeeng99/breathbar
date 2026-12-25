//! PURE: the programs that are part of Windows (SPEC-0032 §3.10), for two
//! questions. "Is it the system?" (`is_system`, rule 4 of §3.5): it goes to the
//! system row, so no row can quit it. "Is it never quit?" (`never_quit`, the
//! deny-list): the same names, and Explorer, which has a row like an app. The
//! names are from memory: none was seen running.

/// The program that holds the desktop, the taskbar and the folder windows.
pub const EXPLORER: &str = "explorer";

/// In lower case, without `.exe`.
const SYSTEM: &[&str] = &[
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "smss",
    "svchost",
    "dwm",
    "sihost",
    "taskhostw",
    "fontdrvhost",
    "ctfmon",
    "audiodg",
    "conhost",
    "dllhost",
    "runtimebroker",
    "applicationframehost",
    "shellexperiencehost",
    "startmenuexperiencehost",
    "searchhost",
    "searchapp",
    "textinputhost",
    "logonui",
    "lockapp",
    "securityhealthsystray",
    "msmpeng",
    "system",
    "registry",
    "memory compression",
];

/// `program` is a file name in lower case, without `.exe`; here and below.
pub fn is_system(program: &str) -> bool {
    SYSTEM.contains(&program)
}

pub fn never_quit(program: &str) -> bool {
    program == EXPLORER || is_system(program)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn all_names() -> impl Iterator<Item = &'static str> {
        std::iter::once(EXPLORER).chain(SYSTEM.iter().copied())
    }

    /// AC-8: the table of §3.10 and the list are the same, so a name can neither
    /// be lost here nor be missing there.
    #[test]
    fn the_spec_has_the_same_names() {
        let spec =
            include_str!("../../../docs/specs/SPEC-0032-windows-linux-processes-and-quit.md");
        let row = spec
            .lines()
            .find_map(|line| line.strip_prefix("| Windows names | "));
        let row = row.expect("the row").trim_end_matches([' ', '|']);
        assert!(row.split(", ").eq(all_names()), "{row}");
    }

    #[test]
    fn what_differs_is_explorer() {
        for name in all_names() {
            assert_eq!(*name, name.to_lowercase());
            assert!(!name.ends_with(".exe"));
            assert!(never_quit(name), "{name}");
            assert_eq!(is_system(name), name != EXPLORER, "{name}");
        }
        for name in ["notepad", "chrome", "code", "svchost.exe", ""] {
            assert!(!is_system(name) && !never_quit(name), "{name}");
        }
    }
}
