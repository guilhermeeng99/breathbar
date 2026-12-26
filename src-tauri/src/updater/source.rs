//! The plugin-backed [`Source`] (SPEC-0022 §3.4). Runs on the updater thread;
//! the plugin's async calls go through `tauri::async_runtime::block_on`.

use std::time::Duration;

use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use super::machine::{Found, Source, Staged};
use super::status::SrcErr;

/// `UpdaterBuilder::timeout` for the check.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// `Update::timeout` for the download.
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

pub struct PluginSource<R: Runtime> {
    pub app: AppHandle<R>,
    pub endpoint: Url,
    /// Debug-only `BREATHBAR_UPDATER_NO_ESCALATION=1` (§3.4): never reach the
    /// plugin's `osascript … with administrator privileges` path.
    pub no_escalation: bool,
}

/// The kind of a plugin error (only the kind is logged, §3.4).
pub fn kind(e: &Error) -> SrcErr {
    match e {
        Error::Reqwest(_) | Error::Network(_) => SrcErr::Network,
        Error::ReleaseNotFound => SrcErr::NotFound,
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => SrcErr::Signature,
        Error::TargetNotFound(_)
        | Error::TargetsNotFound(_)
        | Error::UnsupportedArch
        | Error::UnsupportedOs => SrcErr::Target,
        Error::Io(_)
        | Error::PreviousAppNotRestored(_)
        | Error::TempDirNotOnSameMountPoint
        | Error::TempDirNotFound
        | Error::BinaryNotFoundInArchive
        | Error::InvalidUpdaterFormat
        | Error::FailedToDetermineExtractPath => SrcErr::Install,
        _ => SrcErr::Other,
    }
}

/// The plugin never sees a proxy for a loopback endpoint (debug end-to-end
/// runs and the mock-server test); release endpoints are GitHub's.
fn is_loopback(url: &Url) -> bool {
    matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

impl<R: Runtime> PluginSource<R> {
    fn log_err(e: Error) -> SrcErr {
        let k = kind(&e);
        if let Error::PreviousAppNotRestored(p) = &e {
            log::error!("update: the previous app was left at {}", p.display());
        }
        log::debug!("update: plugin error: {e}");
        k
    }

    /// §3.4 `NO_ESCALATION`: a temp file next to the bundle must be writable.
    fn can_write_next_to_bundle() -> bool {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let Some(dir) = exe.ancestors().nth(4) else {
            return false;
        };
        let probe = dir.join(format!(".breathbar-update-probe-{}", std::process::id()));
        let ok = std::fs::write(&probe, b"").is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    }
}

impl<R: Runtime> Source for PluginSource<R> {
    type Update = Update;

    fn check(&self) -> Result<Option<Found<Update>>, SrcErr> {
        let mut builder = self
            .app
            .updater_builder()
            .endpoints(vec![self.endpoint.clone()])
            .map_err(Self::log_err)?
            .timeout(CHECK_TIMEOUT);
        if is_loopback(&self.endpoint) {
            builder = builder.no_proxy();
        }
        let updater = builder.build().map_err(Self::log_err)?;
        let found = tauri::async_runtime::block_on(updater.check()).map_err(Self::log_err)?;
        Ok(found.map(|update| Found {
            version: update.version.clone(),
            update,
        }))
    }

    fn download(&self, found: &Found<Update>) -> Result<Vec<u8>, SrcErr> {
        let mut update = found.update.clone();
        update.timeout = Some(DOWNLOAD_TIMEOUT);
        tauri::async_runtime::block_on(update.download(|_, _| {}, || {})).map_err(Self::log_err)
    }

    fn install(&self, staged: &Staged<Update>) -> Result<(), SrcErr> {
        if self.no_escalation && !Self::can_write_next_to_bundle() {
            log::error!("update: bundle folder not writable and NO_ESCALATION is set");
            return Err(SrcErr::Install);
        }
        staged
            .found
            .update
            .install(&staged.bytes)
            .map_err(Self::log_err)
    }

    fn restart(&self) {
        self.app.request_restart();
    }
}

// The plugin asks for the running system, and the fixtures are for macOS.
#[cfg(all(test, target_os = "macos"))]
#[path = "mock_server_tests.rs"]
mod mock_server_tests;
