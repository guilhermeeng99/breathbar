//! One app icon → a 40 × 40 px PNG on Linux (SPEC-0032 §3.8). GTK drawing:
//! call on the main thread only.

use std::path::Path;

#[cfg(test)]
pub use super::png_url::DATA_URL_PREFIX;
pub use super::png_url::encode;

/// `data:image/png;base64,…` of the icon that the desktop file names; `None`
/// on any failure.
pub fn data_url(path: &Path) -> Option<String> {
    png(path).map(|bytes| encode(&bytes))
}

// SPEC-0032 fills this: `Icon=` as a file or a name of the icon theme.
fn png(_path: &Path) -> Option<Vec<u8>> {
    None
}
