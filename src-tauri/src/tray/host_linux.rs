//! Whether this desktop shows tray icons (SPEC-0033 §3.6). GNOME shows none
//! without an extension, and there is no error.

use std::sync::atomic::{AtomicBool, Ordering};

/// `false` until something says that there is a tray. Nothing does yet, so every
/// start by hand opens the panel.
// SPEC-0033 fills this.
static PRESENT: AtomicBool = AtomicBool::new(false);

/// In `setup`, before the panel and the icon.
// SPEC-0033 fills this: asks the session bus for the tray, and follows it.
pub fn watch() {}

pub fn present() -> bool {
    PRESENT.load(Ordering::Relaxed)
}

/// The app goes on without an icon: the panel then opens as a window.
pub fn created(result: tauri::Result<()>) {
    if let Err(e) = result {
        log::error!("tray: could not create the icon: {e}");
        PRESENT.store(false, Ordering::Relaxed);
    }
}
