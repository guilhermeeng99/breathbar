//! The deny-list (SPEC-0014 §3.3, FR-32). PURE: no file system access, so
//! both cryptex spellings are matched as text.

#[cfg(target_os = "macos")]
use std::path::Path;

#[cfg(target_os = "linux")]
pub use super::deny_linux::check;
#[cfg(target_os = "windows")]
pub use super::deny_windows::check;
#[cfg(target_os = "macos")]
use crate::processes::paths::{file_name, in_xpc_bundle};

/// Who "self" is: `app.config().identifier` lower-cased and our own pid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DenyContext {
    pub self_key: String,
    pub self_pid: i32,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // the system paths are SPEC-0032's
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DenyReason {
    /// FR-32's list (and launchd, rule 5).
    Listed,
    SelfApp,
    SystemPath,
    SharedService,
}

/// Rule 1: bundle ids read from each app's `Info.plist` on macOS 27.
#[cfg(target_os = "macos")]
const LISTED_IDS: [&str; 4] = [
    "com.apple.finder",
    "com.apple.dock",
    "com.apple.systemuiserver",
    "com.apple.loginwindow",
];

/// Rule 1: executable names (`exe:`/`name:` keys) and `bundle:` stems.
#[cfg(target_os = "macos")]
const LISTED_NAMES: [&str; 5] = [
    "Finder",
    "Dock",
    "SystemUIServer",
    "loginwindow",
    "WindowServer",
];

/// Rule 3: system locations; `/usr/bin/` stays allowed.
#[cfg(target_os = "macos")]
const SYSTEM_PREFIXES: [&str; 4] = ["/System/", "/usr/libexec/", "/usr/sbin/", "/sbin/"];

/// Rule 3's exception, after an optional cryptex prefix (no leading `/`).
#[cfg(target_os = "macos")]
const APP_DIRS: [&str; 2] = [
    "System/Applications/",
    "System/Library/CoreServices/Applications/",
];

/// Cryptex roots; one `<name>` segment follows each.
#[cfg(target_os = "macos")]
const CRYPTEX_ROOTS: [&str; 2] = ["/System/Volumes/Preboot/Cryptexes/", "/System/Cryptexes/"];

/// The parts of a row key (SPEC-0005 §3.4).
#[cfg(target_os = "macos")]
enum KeyKind<'a> {
    BundleId(&'a str),
    Bundle(&'a Path),
    Exe(&'a Path),
    Name(&'a str),
}

#[cfg(target_os = "macos")]
fn parse(key: &str) -> (bool, KeyKind<'_>) {
    let (own, rest) = match key.strip_prefix("own:") {
        Some(rest) => (true, rest),
        None => (false, key),
    };
    let kind = if let Some(p) = rest.strip_prefix("exe:") {
        KeyKind::Exe(Path::new(p))
    } else if let Some(n) = rest.strip_prefix("name:") {
        KeyKind::Name(n)
    } else if let Some(p) = rest.strip_prefix("bundle:") {
        KeyKind::Bundle(Path::new(p))
    } else {
        KeyKind::BundleId(rest)
    };
    (own, kind)
}

/// `Some(reason)` when the row must never be quit (any rule matches).
#[cfg(target_os = "macos")]
pub fn check(
    key: &str,
    bundle_path: Option<&Path>,
    pids: &[i32],
    ctx: &DenyContext,
) -> Option<DenyReason> {
    // Rule 5: launchd (and nonsense pids).
    if pids.iter().any(|&pid| pid <= 1) {
        return Some(DenyReason::Listed);
    }
    // Rule 2.
    if key == ctx.self_key || pids.contains(&ctx.self_pid) {
        return Some(DenyReason::SelfApp);
    }
    let (own, kind) = parse(key);
    // Rule 1.
    let listed = match &kind {
        KeyKind::BundleId(id) => LISTED_IDS.contains(id),
        KeyKind::Bundle(p) => p
            .file_stem()
            .is_some_and(|s| LISTED_NAMES.iter().any(|n| s == *n)),
        KeyKind::Exe(p) => LISTED_NAMES.contains(&file_name(p).as_str()),
        KeyKind::Name(n) => LISTED_NAMES.contains(n),
    };
    if listed {
        return Some(DenyReason::Listed);
    }
    // Rule 3.
    let exe = match kind {
        KeyKind::Exe(p) => Some(p),
        _ => None,
    };
    if bundle_path.or(exe).is_some_and(is_system_path) {
        return Some(DenyReason::SystemPath);
    }
    // Rule 4.
    if own && exe.is_some_and(in_xpc_bundle) {
        return Some(DenyReason::SharedService);
    }
    None
}

/// Rule 3: under a system prefix and not an app in a system Applications
/// folder (directly or inside a cryptex).
#[cfg(target_os = "macos")]
pub fn is_system_path(path: &Path) -> bool {
    let text = path.to_string_lossy();
    if !SYSTEM_PREFIXES.iter().any(|p| text.starts_with(p)) {
        return false;
    }
    let rest = CRYPTEX_ROOTS
        .iter()
        .find_map(|root| text.strip_prefix(root))
        .map(|inside| inside.split_once('/').map_or("", |(_, after)| after))
        .or_else(|| text.strip_prefix('/'))
        .unwrap_or("");
    !APP_DIRS.iter().any(|dir| rest.starts_with(dir))
}
