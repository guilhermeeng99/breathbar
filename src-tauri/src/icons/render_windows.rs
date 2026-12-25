//! One app icon → a 40 × 40 px PNG on Windows (SPEC-0032 §3.8).

use std::path::Path;

use tauri::AppHandle;

use super::Job;
#[cfg(test)]
pub use super::png_url::DATA_URL_PREFIX;
pub use super::png_url::encode;

/// `data:image/png;base64,…` of the program or package; `None` on any failure.
pub fn data_url(path: &Path) -> Option<String> {
    png(path).map(|bytes| encode(&bytes))
}

// SPEC-0032 fills this: the image of the shell and the pure `to_rgba`.
fn png(_path: &Path) -> Option<Vec<u8>> {
    None
}

/// Runs a render on the lasting `icons` thread: Microsoft advises against the
/// UI thread.
// SPEC-0032 fills this: the thread. Until then the caller's worker runs it.
pub fn dispatch(_app: &AppHandle, job: Job) -> Result<(), String> {
    job();
    Ok(())
}
