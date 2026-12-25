//! PURE: terminals and code editors of Windows, whose children get their own rows
//! (SPEC-0032 §3.5). The names are from memory.

/// File names in lower case, without `.exe`.
const DEV_HOSTS: &[&str] = &[
    "windowsterminal",
    "cmd",
    "powershell",
    "powershell_ise",
    "pwsh",
    "mintty",
    "conemu",
    "conemu64",
    "alacritty",
    "wezterm-gui",
    "hyper",
    "tabby",
    "warp",
    "code",
    "code - insiders",
    "vscodium",
    "cursor",
    "windsurf",
    "zed",
    "devenv",
    "studio64",
    "idea64",
    "pycharm64",
    "webstorm64",
    "goland64",
    "clion64",
    "rider64",
    "phpstorm64",
    "rubymine64",
    "datagrip64",
    "rustrover64",
];

/// `id` is an app row's `bundle_id`: the program's file name in lower case (`code.exe`).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_dev_host(id: &str) -> bool {
    is_host_program(id.strip_suffix(".exe").unwrap_or(id))
}

/// `program` is a file name in lower case, without `.exe`.
pub fn is_host_program(program: &str) -> bool {
    DEV_HOSTS.contains(&program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminals_and_editors() {
        for id in [
            "windowsterminal.exe",
            "code.exe",
            "code - insiders.exe",
            "idea64.exe",
            "cmd.exe",
        ] {
            assert!(is_dev_host(id), "{id}");
        }
        for id in [
            "chrome.exe",
            "explorer.exe",
            "xcode.exe",
            "code.exe.exe",
            "",
        ] {
            assert!(!is_dev_host(id), "{id}");
        }
        assert_eq!(DEV_HOSTS.len(), 31, "the table of §3.5");
        for name in DEV_HOSTS {
            assert_eq!(*name, name.to_lowercase());
        }
    }
}
