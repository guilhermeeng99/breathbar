//! Sleep/wake and thermal/power notifications (SPEC-0004 §3.8). Registered once
//! from `setup`, on the main thread. Each block only sends a `Msg`.

use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use block2::RcBlock;
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNotificationName,
    NSProcessInfoPowerStateDidChangeNotification, NSProcessInfoThermalStateDidChangeNotification,
};

use super::Msg;
use super::frontmost::{self, FrontSource};

fn observe(center: &NSNotificationCenter, name: &NSNotificationName, tx: &Sender<Msg>, msg: Msg) {
    let tx = tx.clone();
    let block = RcBlock::new(move |_n: NonNull<NSNotification>| {
        // The worker re-reads the values itself; a closed channel only happens
        // when the process is exiting.
        let _ = tx.send(msg);
    });
    // SAFETY: `name` is a valid notification name, there is no object filter,
    // queue None runs the block on the posting thread, and the block only sends
    // on a channel (Send + Sync). The returned token is dropped on purpose: the
    // centre keeps it alive until removeObserver, which Breathbar never calls.
    let _token = unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
    };
}

/// Registers the four observers, plus the frontmost-app one (SPEC-0007). The notification centres keep them alive for
/// the life of the app.
pub fn register(tx: &Sender<Msg>, front: &Arc<FrontSource>) {
    if objc2::MainThreadMarker::new().is_none() {
        log::error!("sampler: observers registered off the main thread");
    }
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: extern statics provided by AppKit/Foundation, valid for the process.
    let (will_sleep, did_wake, thermal, power) = unsafe {
        (
            NSWorkspaceWillSleepNotification,
            NSWorkspaceDidWakeNotification,
            NSProcessInfoThermalStateDidChangeNotification,
            NSProcessInfoPowerStateDidChangeNotification,
        )
    };
    observe(&workspace, will_sleep, tx, Msg::WillSleep);
    observe(&workspace, did_wake, tx, Msg::DidWake);
    let default = NSNotificationCenter::defaultCenter();
    observe(&default, thermal, tx, Msg::SystemChanged);
    observe(&default, power, tx, Msg::SystemChanged);
    frontmost::register(front);
    log::debug!("sampler: observers registered");
}
