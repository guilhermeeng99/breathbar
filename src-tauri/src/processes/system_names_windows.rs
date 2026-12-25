//! PURE: the programs that are part of Windows (SPEC-0032 §3.10). Rule 4 of §3.5
//! puts them in the system row, all but Explorer, and the deny-list never quits
//! them. The names are from memory: none was seen running.

/// The program that holds the desktop, the taskbar and the folder windows. It
/// has a row like an app, and is never quit.
pub const EXPLORER: &str = "explorer";

/// In lower case, without `.exe`.
pub const NAMES: &[&str] = &[
    EXPLORER,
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

/// `program` is a file name in lower case, without `.exe`.
pub fn is_system(program: &str) -> bool {
    NAMES.contains(&program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_lower_case_without_extension() {
        for name in NAMES {
            assert_eq!(*name, name.to_lowercase());
            assert!(!name.ends_with(".exe"));
            assert!(is_system(name));
        }
        for name in ["notepad", "chrome", "code", "svchost.exe", ""] {
            assert!(!is_system(name), "{name}");
        }
    }
}
