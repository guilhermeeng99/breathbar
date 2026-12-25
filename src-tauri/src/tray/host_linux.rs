//! Whether this desktop shows tray icons (SPEC-0033 §3.6). GNOME shows none
//! without an extension, and there is no error. The program that shows them
//! owns a name on the session bus.

use std::sync::atomic::{AtomicBool, Ordering};

use gio::glib::VariantTy;
use gio::prelude::*;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const BUS: &str = "org.freedesktop.DBus";
const BUS_PATH: &str = "/org/freedesktop/DBus";
/// A bus that does not answer must not hold the start.
const ANSWER_MS: i32 = 1_000;

static PRESENT: AtomicBool = AtomicBool::new(false);
static SESSION_BUS: AtomicBool = AtomicBool::new(false);

fn set_present(present: bool, why: &str) {
    if PRESENT.swap(present, Ordering::Relaxed) != present {
        log::info!("tray: this desktop shows icons: {present} ({why})");
    }
}

/// In `setup`, before the panel and the icon: asks the session bus for the
/// tray, and follows it for the life of the app. No bus and no answer are "no
/// tray". Main thread: the signal comes back through its event loop.
pub fn watch() {
    #[cfg(debug_assertions)]
    if let Ok(forced) = std::env::var("BREATHBAR_TRAY") {
        log::warn!("tray: BREATHBAR_TRAY={forced:?} replaces the question");
        return set_present(forced == "yes", "forced");
    }
    if let Err(e) = follow() {
        log::warn!("tray: could not ask for the tray, so there is none: {e}");
    }
}

fn follow() -> Result<(), gio::glib::Error> {
    // Not `gio::bus_watch_name`: its closure panics when there is no bus.
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    SESSION_BUS.store(true, Ordering::Relaxed);
    // Before the question, so that no change in between is lost.
    let subscription = bus.subscribe_to_signal(
        Some(BUS),
        Some(BUS),
        Some("NameOwnerChanged"),
        Some(BUS_PATH),
        Some(WATCHER),
        gio::DBusSignalFlags::NONE,
        |signal| {
            // The name, its old owner and its new one, empty for "nobody".
            if let Some((_, _, new)) = signal.parameters.get::<(String, String, String)>() {
                set_present(!new.is_empty(), "the tray started or ended");
            }
        },
    );
    // Dropping it would end the subscription; it lives as long as the app.
    std::mem::forget(subscription);
    set_present(has_owner(&bus, WATCHER)?, "asked at the start");
    Ok(())
}

fn has_owner(bus: &gio::DBusConnection, name: &str) -> Result<bool, gio::glib::Error> {
    let reply = bus.call_sync(
        Some(BUS),
        BUS_PATH,
        BUS,
        "NameHasOwner",
        Some(&(name,).to_variant()),
        Some(VariantTy::new("(b)").expect("a valid type")),
        gio::DBusCallFlags::NONE,
        ANSWER_MS,
        gio::Cancellable::NONE,
    )?;
    Ok(reply.get::<(bool,)>().is_some_and(|(owned,)| owned))
}

pub fn present() -> bool {
    PRESENT.load(Ordering::Relaxed)
}

/// For the line that `run` writes to the log.
pub fn session_bus() -> bool {
    SESSION_BUS.load(Ordering::Relaxed)
}

/// Somebody used the icon or its menu, so there is a tray.
pub fn seen() {
    set_present(true, "the icon was used");
}

/// The app goes on without an icon: the panel then opens as a window.
pub fn created(result: tauri::Result<()>) {
    if let Err(e) = result {
        log::error!("tray: could not create the icon: {e}");
        set_present(false, "no icon");
    }
}

#[cfg(test)]
mod live_ci {
    use std::time::{Duration, Instant};

    use super::*;

    /// A second program on the bus, which starts and ends the tray.
    fn other_program() -> gio::DBusConnection {
        let address =
            gio::dbus_address_get_for_bus_sync(gio::BusType::Session, gio::Cancellable::NONE)
                .expect("a session bus: run under dbus-run-session");
        gio::DBusConnection::for_address_sync(
            &address,
            gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
            None,
            gio::Cancellable::NONE,
        )
        .expect("a second connection")
    }

    fn ask_bus(bus: &gio::DBusConnection, method: &str, args: &gio::glib::Variant) {
        bus.call_sync(
            Some(BUS),
            BUS_PATH,
            BUS,
            method,
            Some(args),
            None,
            gio::DBusCallFlags::NONE,
            ANSWER_MS,
            gio::Cancellable::NONE,
        )
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    }

    /// Runs the event loop, as the app does, until the signal arrived.
    fn wait_for(expected: bool) -> Duration {
        let start = Instant::now();
        while present() != expected && start.elapsed() < Duration::from_secs(5) {
            gio::glib::MainContext::default().iteration(false);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(present(), expected);
        start.elapsed()
    }

    /// SPEC-0033 AC-14: a tray that starts later is noticed, and one that ends.
    #[test]
    #[ignore = "real computer: CI"]
    fn the_tray_is_followed() {
        let other = other_program();
        assert!(!has_owner(&other, WATCHER).unwrap(), "CI has no tray");
        assert!(has_owner(&other, BUS).unwrap(), "the bus owns its own name");

        follow().unwrap();
        assert!(session_bus());
        assert!(!present());

        ask_bus(&other, "RequestName", &(WATCHER, 0u32).to_variant());
        println!("a tray that started: noticed after {:?}", wait_for(true));
        ask_bus(&other, "ReleaseName", &(WATCHER,).to_variant());
        println!("a tray that ended: noticed after {:?}", wait_for(false));

        seen();
        assert!(present(), "a click on the icon is proof enough");
    }
}
