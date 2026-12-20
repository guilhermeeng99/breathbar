//! What the two normal windows share (SPEC-0016 §3.8): the onboarding and
//! Settings windows each bring a Dock icon, keep the panel from hiding the
//! app, and take Reopen. Main thread unless noted.

use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow};

/// Focus order: onboarding first.
pub const LABELS: [&str; 2] = ["onboarding", "settings"];

/// A window shows itself after this long without its ready signal.
const READY_FALLBACK: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Regular,
    Accessory,
}

/// The labels of the normal windows that exist (open, maybe still hidden).
pub fn open_labels(app: &AppHandle) -> Vec<&'static str> {
    LABELS
        .into_iter()
        .filter(|l| app.get_webview_window(l).is_some())
        .collect()
}

pub fn any_open(app: &AppHandle) -> bool {
    !open_labels(app).is_empty()
}

/// PURE. The Dock stays while another normal window remains.
pub fn policy_after_close(open: &[&str], closing: &str) -> Policy {
    if open.iter().any(|l| *l != closing) {
        Policy::Regular
    } else {
        Policy::Accessory
    }
}

pub fn bring_forward(w: &WebviewWindow) {
    for (what, result) in [
        ("unminimize", w.unminimize()),
        ("show", w.show()),
        ("focus", w.set_focus()),
    ] {
        if let Err(e) = result {
            log::error!("{} window: {what} failed: {e}", w.label());
        }
    }
}

/// Reopen with a normal window open brings the first one forward (FR-66).
pub fn focus_first_open(app: &AppHandle) -> bool {
    let Some(w) = LABELS.into_iter().find_map(|l| app.get_webview_window(l)) else {
        return false;
    };
    log::debug!("{} window: focus existing", w.label());
    bring_forward(&w);
    true
}

/// Posts `f` to the main thread (commands run on Tauri's thread pool).
pub fn post(app: &AppHandle, what: &'static str, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || f(&handle)) {
        log::error!("windows: could not post {what} to the main thread: {e}");
    }
}

/// Shows `label` if it still exists and is hidden. Returns whether it did.
pub fn show_if_hidden(app: &AppHandle, label: &str) -> bool {
    match app.get_webview_window(label) {
        Some(w) if !w.is_visible().unwrap_or(false) => {
            bring_forward(&w);
            true
        }
        _ => false,
    }
}

/// A broken frontend must not leave an invisible window with a Dock icon.
/// Any thread.
pub fn arm_ready_fallback(app: &AppHandle, label: &'static str) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(READY_FALLBACK);
        post(&handle, "the ready fallback", move |app| {
            if show_if_hidden(app, label) {
                log::warn!("{label} window: no ready signal, shown anyway");
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0016 AC-5.
    #[test]
    fn the_dock_stays_while_another_window_is_open() {
        let both = ["onboarding", "settings"];
        assert_eq!(policy_after_close(&both, "settings"), Policy::Regular);
        assert_eq!(policy_after_close(&both, "onboarding"), Policy::Regular);
        assert_eq!(
            policy_after_close(&["settings"], "settings"),
            Policy::Accessory
        );
        assert_eq!(policy_after_close(&[], "onboarding"), Policy::Accessory);
    }
}
