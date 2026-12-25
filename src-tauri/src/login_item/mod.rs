//! Launch at login (FR-60, SPEC-0016 §3.2, ADR-0009). macOS is the source of
//! truth: Breathbar stores no flag of its own and reads
//! `SMAppService.mainAppService.status` whenever a window asks. PURE: the
//! status mapping, when to call, error classification and availability. The
//! service lives in `service.rs`, the managed state in `apply.rs`.

pub mod apply;
#[cfg(any(test, target_os = "linux"))]
mod autostart;
#[cfg(any(test, target_os = "windows"))]
mod run_key;
pub mod service;

#[cfg(any(test, not(target_os = "macos")))]
use std::path::PathBuf;

use serde::Serialize;
#[cfg(any(test, not(target_os = "macos")))]
use tauri::utils::config::BundleType;

pub const CHANGED_EVENT: &str = "login-item:changed";

/// What the switch shows: `"on"` | `"off"` | `"needsApproval"` | `"unavailable"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoginState {
    On,
    Off,
    NeedsApproval,
    Unavailable,
}

/// Why `set_login_item` failed: `"signature"` | `"failed"` | `"unavailable"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoginItemError {
    Signature,
    Failed,
    Unavailable,
}

/// An `NSError` reduced to what the classification needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawError {
    /// The domain is `SMAppServiceErrorDomain`.
    pub sm_domain: bool,
    pub code: isize,
}

/// `kSMErrorInvalidSignature` (SMErrors.h).
pub const ERR_INVALID_SIGNATURE: isize = 3;
/// `kSMErrorAlreadyRegistered` (SMErrors.h).
pub const ERR_ALREADY_REGISTERED: isize = 12;

/// `SMAppServiceStatus` → state. `NotFound` (3) is what a never-registered
/// main app reports on macOS 27, so it means "off" (§3.2).
pub fn map_status(raw: isize) -> LoginState {
    match raw {
        1 => LoginState::On,
        2 => LoginState::NeedsApproval,
        0 | 3 => LoginState::Off,
        other => {
            log::warn!("login item: unknown status {other}, read as off");
            LoginState::Off
        }
    }
}

/// Whether `register` (enable) or `unregister` (disable) must be called.
/// Unregistering an unregistered main app is an error on macOS 27 (code 1),
/// so "off when already off" calls nothing.
pub fn needs_call(desired: bool, before: LoginState) -> bool {
    if desired {
        before != LoginState::On
    } else {
        matches!(before, LoginState::On | LoginState::NeedsApproval)
    }
}

/// A register that "worked" (no error, or already registered).
pub fn register_claims_success(err: Option<RawError>) -> bool {
    match err {
        None => true,
        Some(e) => e.sm_domain && e.code == ERR_ALREADY_REGISTERED,
    }
}

/// The outcome of a change, from the call's error and the status re-read
/// after it (§3.2's table). Codes count only in `SMAppServiceErrorDomain`.
pub fn classify(
    desired: bool,
    err: Option<RawError>,
    after: LoginState,
) -> Result<LoginState, LoginItemError> {
    if desired {
        if matches!(after, LoginState::On | LoginState::NeedsApproval) {
            return Ok(after);
        }
        if register_claims_success(err) {
            // Status still off although register said yes (logged by apply).
            return Err(LoginItemError::Failed);
        }
    } else {
        if after == LoginState::Off {
            return Ok(LoginState::Off);
        }
        if err.is_none() {
            log::warn!("login item: unregister returned no error but status is {after:?}");
            return Ok(after);
        }
    }
    match err {
        Some(e) if e.sm_domain && e.code == ERR_INVALID_SIGNATURE => Err(LoginItemError::Signature),
        _ => Err(LoginItemError::Failed),
    }
}

/// Only an installed app bundle can be a login item: the running bundle is a
/// `.app` whose Info.plist id is the configured identifier. `bun tauri dev`
/// runs from `target/debug/` and is not.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn is_available(bundle_path: &str, bundle_id: Option<&str>, expected_id: &str) -> bool {
    bundle_path.trim_end_matches('/').ends_with(".app") && bundle_id == Some(expected_id)
}

/// What `setup` reads about the running bundle, behind a seam so tests can
/// fake it. `bundle_identifier` is `-[NSBundle bundleIdentifier]`, which
/// SPEC-0015's attribution swizzle can change: availability never uses it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub trait BundleInfo {
    fn path(&self) -> String;
    /// `CFBundleIdentifier` from the Info.plist (`objectForInfoDictionaryKey:`).
    fn info_plist_id(&self) -> Option<String>;
    fn bundle_identifier(&self) -> Option<String>;
}

/// The availability read of `setup` (§3.2).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn availability(info: &dyn BundleInfo, expected_id: &str) -> bool {
    let plist_id = info.info_plist_id();
    let available = is_available(&info.path(), plist_id.as_deref(), expected_id);
    if available && info.bundle_identifier() != plist_id {
        log::warn!("login item: bundleIdentifier differs from the Info.plist id");
    }
    available
}

/// The program that a login entry must start (SPEC-0035 §3.2). `None` for a
/// build that is not a package: the switch then shows "unavailable". An AppImage
/// runs from a mount point that is gone after the exit, so its own file counts;
/// the AppImage runtime names it in `$APPIMAGE`.
#[cfg(any(test, not(target_os = "macos")))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn packaged_exe(
    kind: Option<BundleType>,
    exe: Option<PathBuf>,
    appimage: Option<PathBuf>,
) -> Option<PathBuf> {
    match kind? {
        BundleType::Nsis | BundleType::Deb => exe,
        // On Linux "has a root" is "is absolute"; Windows runs this test too.
        BundleType::AppImage => appimage.filter(|file| file.has_root()),
        _ => None,
    }
}

/// The log line that names the package: scripts/preview waits for it, because only a
/// packaged build can show that the bundler wrote its kind into the program.
#[cfg(any(test, not(target_os = "macos")))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn package_line(kind: Option<&BundleType>, available: bool) -> String {
    let kind = kind.map_or("none".to_owned(), |kind| format!("{kind:?}"));
    let switch = if available {
        "available"
    } else {
        "unavailable"
    };
    format!("login item: package {kind}, {switch}")
}

#[cfg(test)]
mod tests;
