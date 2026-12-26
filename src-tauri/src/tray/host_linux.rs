//! Whether this desktop shows tray icons (SPEC-0033 §3.6). GNOME shows none
//! without an extension, and there is no error. The program that shows them
//! owns a name on the session bus. What follows from the answers is in `host`.
//! Main thread: the answers come back through its event loop.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use gio::DBusCallFlags as Flags;
use gio::glib::{self, Variant, VariantTy};
use gio::prelude::*;
use tauri::AppHandle;

use super::host::{Host, Tray};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const BUS: &str = "org.freedesktop.DBus";
const BUS_PATH: &str = "/org/freedesktop/DBus";
/// A bus or a desktop that does not answer must not hold the start.
const ANSWER_MS: i32 = 1_000;
/// GLib then waits for an answer for as long as the other program lives.
const NO_LIMIT: i32 = i32::MAX;

static TRAY: Mutex<Tray> = Mutex::new(Tray::NEW);
static SESSION_BUS: AtomicBool = AtomicBool::new(false);

fn lock() -> MutexGuard<'static, Tray> {
    TRAY.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `why` is for the log, when the user can reach the icon now, or no more.
fn change<T>(why: &str, f: impl FnOnce(&mut Tray) -> T) -> T {
    let mut tray = lock();
    let before = tray.present();
    let result = f(&mut tray);
    if tray.present() != before {
        log::info!("tray: this desktop shows our icon: {} ({why})", !before);
    }
    result
}

/// In `setup`: asks the session bus for the tray, makes the icon, and follows
/// the tray for the life of the app. No bus and no answer are "no tray".
pub fn start(app: &AppHandle) {
    // Not `gio::bus_watch_name`: its closure panics when there is no bus.
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE);
    let bus = bus.inspect_err(|e| log::warn!("tray: no session bus, so there is no tray: {e}"));
    SESSION_BUS.store(bus.is_ok(), Ordering::Relaxed);
    let found = match &bus {
        Ok(bus) => found_by_others(bus, &app.config().identifier),
        Err(_) => Some(false),
    };
    lock().set_found(found);
    // An icon that comes late gets what it missed.
    let late = {
        let app = app.clone();
        move |host, why: &str| {
            if heard(&app, host, why) {
                super::refresh(&app);
            }
        }
    };
    let host = match (forced(), &bus) {
        (Some(host), _) => host,
        (None, Ok(bus)) => {
            // Before the question, so that no change in between is lost.
            follow(bus, late.clone());
            ask(bus, ANSWER_MS)
        }
        (None, Err(_)) => Host::Missing,
    };
    heard(app, host, "asked at the start");
    if let (Host::Silent, Ok(bus)) = (host, &bus) {
        log::warn!("tray: the desktop does not answer yet, so the icon has to wait");
        ask_without_waiting(bus, late);
    }
}

/// `BREATHBAR_TRAY=yes|no` replaces the question in debug builds.
fn forced() -> Option<Host> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let value = std::env::var("BREATHBAR_TRAY").ok()?;
    log::warn!("tray: BREATHBAR_TRAY={value:?} replaces the question");
    Some(match value.as_str() {
        "yes" => Host::Answers,
        _ => Host::Missing,
    })
}

/// Makes the icon when it is time for it. Returns whether it is new.
fn heard(app: &AppHandle, host: Host, why: &str) -> bool {
    if !change(why, |tray| tray.heard(host)) {
        return false;
    }
    let made = super::create(app);
    if let Err(e) = &made {
        log::error!("tray: could not create the icon: {e}");
    }
    change(why, |tray| tray.icon_made(made.is_ok()));
    made.is_ok()
}

/// Follows who owns the name of the tray.
fn follow(bus: &gio::DBusConnection, told: impl Fn(Host, &str) + Clone + 'static) {
    let subscription = bus.subscribe_to_signal(
        Some(BUS),
        Some(BUS),
        Some("NameOwnerChanged"),
        Some(BUS_PATH),
        Some(WATCHER),
        gio::DBusSignalFlags::NONE,
        move |signal| {
            // The name, its old owner and its new one, empty for "nobody". An
            // icon that exists goes to the new one by itself.
            match signal.parameters.get::<(String, String, String)>() {
                Some((_, _, new)) if new.is_empty() => told(Host::Missing, "the tray ended"),
                Some(_) => ask_without_waiting(signal.connection, told.clone()),
                None => {}
            }
        },
    );
    // Dropping it would end the subscription; it lives as long as the app.
    std::mem::forget(subscription);
}

/// A property that every tray has. The bus tells only that the name is taken;
/// this answer comes from the event loop that also takes a new icon.
fn question() -> Variant {
    (WATCHER, "IsStatusNotifierHostRegistered").to_variant()
}

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

fn ask(bus: &gio::DBusConnection, limit_ms: i32) -> Host {
    host_of(&bus.call_sync(
        Some(WATCHER),
        WATCHER_PATH,
        PROPERTIES,
        "Get",
        Some(&question()),
        None,
        Flags::NO_AUTO_START,
        limit_ms,
        gio::Cancellable::NONE,
    ))
}

fn ask_without_waiting(bus: &gio::DBusConnection, told: impl FnOnce(Host, &str) + 'static) {
    bus.call(
        Some(WATCHER),
        WATCHER_PATH,
        PROPERTIES,
        "Get",
        Some(&question()),
        None,
        Flags::NO_AUTO_START,
        NO_LIMIT,
        gio::Cancellable::NONE,
        move |reply| told(host_of(&reply), "the tray was asked"),
    );
}

/// An error that the tray itself sent is an answer too.
fn host_of(reply: &Result<Variant, glib::Error>) -> Host {
    use gio::DBusError as E;
    let Err(error) = reply else {
        return Host::Answers;
    };
    if error.matches(E::ServiceUnknown) || error.matches(E::NameHasNoOwner) {
        Host::Missing
    } else if E::is_remote_error(error) && !error.matches(E::NoReply) {
        Host::Answers
    } else {
        Host::Silent
    }
}

/// Whether a second start finds this copy: the single-instance plugin, which
/// ran before `setup`, then owns a name on this bus. `None`: could not ask.
fn found_by_others(bus: &gio::DBusConnection, identifier: &str) -> Option<bool> {
    let owned = has_owner(bus, &format!("{identifier}.SingleInstance"));
    owned
        .inspect_err(|e| log::warn!("tray: could not ask for our own name: {e}"))
        .ok()
}

fn has_owner(bus: &gio::DBusConnection, name: &str) -> Result<bool, glib::Error> {
    let reply = bus.call_sync(
        Some(BUS),
        BUS_PATH,
        BUS,
        "NameHasOwner",
        Some(&(name,).to_variant()),
        Some(VariantTy::new("(b)").expect("a valid type")),
        Flags::NONE,
        ANSWER_MS,
        gio::Cancellable::NONE,
    )?;
    Ok(reply.get::<(bool,)>().is_some_and(|(owned,)| owned))
}

pub fn present() -> bool {
    lock().present()
}

/// See `Tray::alone`.
pub fn alone() -> bool {
    lock().alone()
}

/// For the line that `run` writes to the log.
pub fn session_bus() -> bool {
    SESSION_BUS.load(Ordering::Relaxed)
}

/// Somebody used the icon or its menu, so there is a tray.
pub fn seen() {
    change("the icon was used", |tray| tray.heard(Host::Answers));
}

#[cfg(test)]
mod live_ci {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::test_child::{self, Started};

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

    /// What `start` does with an answer, for an icon that can be made.
    fn told(host: Host, why: &str) {
        change(why, |tray| {
            if tray.heard(host) {
                tray.icon_made(true);
            }
        });
    }

    /// SPEC-0033 AC-14: a tray that starts later is noticed, and one that ends.
    #[test]
    #[ignore = "real computer: CI"]
    fn the_tray_is_followed() {
        let other = other_program();
        assert!(!has_owner(&other, WATCHER).unwrap(), "CI has no tray");
        assert!(has_owner(&other, BUS).unwrap(), "the bus owns its own name");
        let ours = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();

        follow(&ours, told);
        assert_eq!(ask(&ours, ANSWER_MS), Host::Missing);
        told(Host::Missing, "asked");
        assert!(!present());

        // GLib refuses the question for the other program, which is an answer.
        ask_bus(&other, "RequestName", &(WATCHER, 0u32).to_variant());
        println!("a tray that started: noticed after {:?}", wait_for(true));
        assert_eq!(ask(&ours, ANSWER_MS), Host::Answers);
        ask_bus(&other, "ReleaseName", &(WATCHER,).to_variant());
        println!("a tray that ended: noticed after {:?}", wait_for(false));

        seen();
        assert!(present(), "a click on the icon is proof enough");

        assert_eq!(found_by_others(&ours, "test.breathbar"), Some(false));
        let name = ("test.breathbar.SingleInstance", 0u32).to_variant();
        ask_bus(&other, "RequestName", &name);
        assert_eq!(found_by_others(&ours, "test.breathbar"), Some(true));
    }

    /// No test of its own: the next one starts it, as a tray.
    #[test]
    #[ignore = "real computer: CI"]
    fn tray_child() {
        if test_child::mode().is_none() {
            return;
        }
        let bus = other_program();
        ask_bus(&bus, "RequestName", &(WATCHER, 0u32).to_variant());
        std::thread::sleep(Duration::from_secs(60));
    }

    /// The bus answers for a desktop that hangs, and the desktop does not.
    #[test]
    #[ignore = "real computer: CI"]
    fn a_tray_that_hangs_costs_one_second() {
        let ours = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
        let there = || has_owner(&ours, WATCHER).unwrap();
        let mut child = test_child::command("tray::host_linux::live_ci::tray_child", "tray");
        let child = Started(child.spawn().expect("a child"));
        test_child::wait_for("tray", || there().then_some(()));
        assert_eq!(ask(&ours, ANSWER_MS), Host::Answers);

        let signal = |signal| {
            // SAFETY: plain numbers; the child is ours and has not been waited for.
            assert_eq!(unsafe { libc::kill(child.pid(), signal) }, 0);
        };
        signal(libc::SIGSTOP);
        assert!(there(), "the bus still knows it");
        let start = Instant::now();
        assert_eq!(ask(&ours, ANSWER_MS), Host::Silent);
        let took = start.elapsed();
        println!("a tray that hangs: given up after {took:?}");
        assert!(took < Duration::from_secs(3));

        let answer = Rc::new(Cell::new(None));
        let copy = answer.clone();
        ask_without_waiting(&ours, move |host, _| copy.set(Some(host)));
        let look = || {
            gio::glib::MainContext::default().iteration(false);
            answer.get()
        };
        for _ in 0..10 {
            assert_eq!(look(), None);
            std::thread::sleep(Duration::from_millis(20));
        }
        signal(libc::SIGCONT);
        assert_eq!(test_child::wait_for("answer", look), Host::Answers);

        drop(child);
        test_child::wait_for("end of the tray", || (!there()).then_some(()));
    }
}
