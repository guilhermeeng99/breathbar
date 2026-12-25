//! Frontmost apps for the runaway rule (SPEC-0007 §3.9): an observer for
//! `NSWorkspaceDidActivateApplicationNotification` pushes each activated pid;
//! the worker's fast job drains them. The lock is held only for a push or a
//! drain, never across AppKit. The list itself is `front_tracker`.

use std::ptr::NonNull;
use std::sync::Arc;

use block2::RcBlock;
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::NSNotification;

use super::front_tracker::lock;
pub use super::front_tracker::{FrontSource, drain};

/// Seeds `current` once with `frontmostApplication()`; main thread (`setup`).
pub fn seed(src: &FrontSource) {
    let pid = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier())
        .filter(|pid| *pid > 0);
    if let Some(pid) = pid {
        lock(src).current = Some(pid);
    }
    log::debug!("sampler: frontmost seeded ({})", pid.is_some());
}

/// Whether the system can say which app is in front (SPEC-0031 §3.8): macOS can.
pub fn known(_: &FrontSource) -> bool {
    true
}

/// Registers the activation observer on the workspace notification centre.
pub fn register(src: &Arc<FrontSource>) {
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    let src = Arc::clone(src);
    let block = RcBlock::new(move |n: NonNull<NSNotification>| {
        // SAFETY: the centre passes a valid notification for the block's duration.
        let n = unsafe { n.as_ref() };
        let Some(info) = n.userInfo() else { return };
        // SAFETY: an extern static provided by AppKit, valid for the process.
        let key = unsafe { NSWorkspaceApplicationKey };
        let Some(obj) = info.objectForKey(key) else {
            return;
        };
        if let Some(app) = obj.downcast_ref::<NSRunningApplication>() {
            let pid = app.processIdentifier();
            if pid > 0 {
                lock(&src).push(pid);
            }
        }
    });
    // SAFETY: an extern static provided by AppKit, valid for the process.
    let name = unsafe { NSWorkspaceDidActivateApplicationNotification };
    // SAFETY: same pattern as observers.rs: a valid name, no object filter,
    // queue None runs the block on the posting thread, and the block only
    // takes a short lock (Send + Sync data). The token is kept alive by the
    // centre for the life of the app.
    let _token = unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
    };
}
