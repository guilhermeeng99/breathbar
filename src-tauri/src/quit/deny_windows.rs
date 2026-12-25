//! PURE: what Breathbar never quits on Windows (SPEC-0032 §3.10).

use std::path::Path;

use super::deny::{DenyContext, DenyReason};

/// Pids up to this one are the idle process and the kernel (`System` is pid 4).
pub const SYSTEM_PIDS: i32 = 4;

/// Programs of Windows, without `.exe`: the desktop, the session, services.
const NAMES: [&str; 30] = [
    "explorer",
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

/// Programs below the Windows folder that a person opens and closes.
const TOOLS: [&str; 8] = [
    "cmd",
    "powershell",
    "powershell_ise",
    "notepad",
    "mspaint",
    "mstsc",
    "snippingtool",
    "charmap",
];

/// `name` is a program of Windows itself. Without case, with or without `.exe`.
fn listed(name: &str) -> bool {
    NAMES.contains(&stem(name).as_str())
}

/// `Some(reason)` when the row must never be quit.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn check(
    key: &str,
    bundle_path: Option<&Path>,
    pids: &[i32],
    ctx: &DenyContext,
) -> Option<DenyReason> {
    if pids.iter().any(|&pid| pid <= SYSTEM_PIDS) {
        return Some(DenyReason::Listed);
    }
    if key == ctx.self_key || pids.contains(&ctx.self_pid) {
        return Some(DenyReason::SelfApp);
    }
    let (own, rest) = match key.strip_prefix("own:") {
        Some(rest) => (true, rest),
        None => (false, key),
    };
    let program = rest
        .strip_prefix("exe:")
        .or_else(|| rest.strip_prefix("name:"))
        .unwrap_or(rest);
    let name = file_name(program);
    if listed(name) {
        return Some(DenyReason::Listed);
    }
    // A tool that someone started in a terminal (`ping`) is theirs to end.
    let bundle = bundle_path.map(|p| p.to_string_lossy());
    let in_windows = in_windows_folder(program) || bundle.as_deref().is_some_and(in_windows_folder);
    if !own && in_windows && !TOOLS.contains(&stem(name).as_str()) {
        return Some(DenyReason::SystemPath);
    }
    None
}

/// The last part of a path. `Path` splits at `\` on Windows only, and these
/// rules are tested on every system.
fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn stem(name: &str) -> String {
    let lower = name.to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
}

/// Below `%systemroot%`, as keys write it, or below a folder `Windows` at the
/// top of a drive, as `bundle_path` has it.
fn in_windows_folder(path: &str) -> bool {
    let lower = path.to_lowercase().replace('/', "\\");
    if lower.starts_with("%systemroot%\\") {
        return true;
    }
    let mut chars = lower.chars();
    chars
        .next()
        .is_some_and(|drive| drive.is_ascii_alphabetic())
        && chars.as_str().starts_with(":\\windows\\")
}

#[cfg(test)]
mod tests {
    use super::super::tests::{SELF_KEY, SELF_PID, ctx};
    use super::*;

    fn denied(key: &str, bundle: Option<&str>) -> Option<DenyReason> {
        check(key, bundle.map(Path::new), &[500], &ctx())
    }

    #[test]
    fn breathbar_and_the_first_pids() {
        let denied = |key, pids: &[i32]| check(key, None, pids, &ctx());
        for pid in [-1, 0, SYSTEM_PIDS] {
            assert_eq!(denied("exe:x", &[500, pid]), Some(DenyReason::Listed));
        }
        assert_eq!(denied(SELF_KEY, &[500]), Some(DenyReason::SelfApp));
        assert_eq!(denied("exe:x", &[SELF_PID]), Some(DenyReason::SelfApp));
        assert_eq!(denied("exe:x", &[SYSTEM_PIDS + 1]), None);
    }

    /// AC-8.
    #[test]
    fn names() {
        // The table of §3.10, written again: a name that is lost shows here.
        let table = "explorer, csrss, wininit, winlogon, services, lsass, smss, svchost, dwm, \
            sihost, taskhostw, fontdrvhost, ctfmon, audiodg, conhost, dllhost, runtimebroker, \
            applicationframehost, shellexperiencehost, startmenuexperiencehost, searchhost, \
            searchapp, textinputhost, logonui, lockapp, securityhealthsystray, msmpeng, system, \
            registry, memory compression";
        let listed = Some(DenyReason::Listed);
        assert_eq!(table.split(", ").count(), NAMES.len());
        for name in table.split(", ").map(str::trim) {
            for key in [
                format!("exe:%systemroot%\\system32\\{name}.exe"),
                format!("exe:d:\\elsewhere\\{name}.exe"),
                format!("own:exe:c:\\x\\{name}.exe"),
                format!("name:{name}"),
                format!("own:name:{name}"),
                format!("exe:C:\\X\\{}.EXE", name.to_uppercase()),
            ] {
                assert_eq!(denied(&key, None), listed, "{key}");
            }
        }
        for key in [
            "exe:c:\\program files\\google\\chrome\\application\\chrome.exe",
            "name:chrome",
            "exe:c:\\apps\\explorer++.exe",
            "exe:c:\\apps\\explorer.exe\\app.exe",
            "exe:c:\\apps\\systeminformer.exe",
        ] {
            assert_eq!(denied(key, None), None, "{key}");
        }
    }

    /// AC-8.
    #[test]
    fn windows_folder() {
        let system = Some(DenyReason::SystemPath);
        let hidden = "exe:%systemroot%\\system32\\somebrokerd.exe";
        assert_eq!(denied(hidden, None), system);
        // `bundle_path` alone is enough, in any case and with either slash.
        for bundle in [
            "C:\\Windows\\System32\\unlisted.exe",
            "d:/windows/unlisted.exe",
        ] {
            assert_eq!(denied("name:unlisted", Some(bundle)), system, "{bundle}");
        }
        for tool in TOOLS {
            let key = format!("exe:%systemroot%\\system32\\{tool}.exe");
            let bundle = format!("C:\\Windows\\System32\\{}.exe", tool.to_uppercase());
            assert_eq!(denied(&key, Some(&bundle)), None, "{tool}");
        }
        for key in [
            "own:exe:%systemroot%\\system32\\ping.exe",
            "exe:c:\\windowsapps\\game.exe",
            "exe:c:\\games\\windows\\game.exe",
            "exe:%systemroot%er\\x.exe",
        ] {
            assert_eq!(denied(key, None), None, "{key}");
        }
    }
}
