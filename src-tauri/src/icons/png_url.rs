//! The `data:` URL of an icon off macOS, where each system makes its PNG in
//! its own way (SPEC-0032 §3.8).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

pub const DATA_URL_PREFIX: &str = "data:image/png;base64,";

/// PNG bytes as a `data:` URL (base64 `STANDARD`).
pub fn encode(png: &[u8]) -> String {
    format!("{DATA_URL_PREFIX}{}", STANDARD.encode(png))
}
