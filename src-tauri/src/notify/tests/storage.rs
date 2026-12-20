//! AC-1 (storage) and AC-5 (suppression).

use super::*;
use crate::notify::Event;
use crate::notify::ledger::{Ledger, StorageNotified};
use crate::notify::thresholds::COOLDOWN_STORAGE;

fn low() -> HealthReport {
    storage(StorageLevel::Low, 20 * GB)
}

fn full() -> HealthReport {
    storage(StorageLevel::Critical, 6 * GB)
}

#[test]
fn ok_to_low_once_even_for_48_hours() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &ok()), none());
    let r = s.step(5, &low());
    assert_eq!(summary(&r), one("deliver storageLow"));
    assert!(r.ledger_changed);
    assert!(matches!(
        &r.outcomes[0],
        Outcome::Deliver(Event::StorageLow { shown_free }) if *shown_free == 20 * GB
    ));
    for t in [10, 60, 24 * H, 48 * H] {
        let r = s.step(t, &low());
        assert_eq!(summary(&r), none(), "{t}");
        assert!(!r.ledger_changed);
    }
}

#[test]
fn low_to_critical_delivers_and_critical_to_low_does_not() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &low()), one("deliver storageLow"));
    let r = s.step(5, &full());
    assert_eq!(summary(&r), one("deliver storageCritical"));
    assert!(matches!(
        &r.outcomes[0],
        Outcome::Deliver(Event::StorageCritical { shown_free, .. }) if *shown_free == 6 * GB
    ));
    assert_eq!(s.at(10, &low()), none());
    assert_eq!(s.at(15, &full()), none());
}

#[test]
fn ok_to_critical_delivers_only_storage_critical() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &full()), one("deliver storageCritical"));
    assert_eq!(s.at(5, &low()), none());
}

#[test]
fn rearm_through_ok_then_cooldown_for_24_hours() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &low()), one("deliver storageLow"));
    assert_eq!(s.at(H, &ok()), none());
    assert_eq!(s.at(2 * H, &low()), one("cooldown storageLow"));
    assert_eq!(s.at(3 * H, &ok()), none());
    assert_eq!(
        s.at(COOLDOWN_STORAGE - 1, &low()),
        one("cooldown storageLow")
    );
    assert_eq!(s.at(COOLDOWN_STORAGE, &ok()), none());
    assert_eq!(
        s.at(COOLDOWN_STORAGE + 5, &low()),
        one("deliver storageLow")
    );
}

#[test]
fn unknown_disk_does_not_rearm() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &low()), one("deliver storageLow"));
    s.known = false;
    let r = s.step(5, &ok());
    assert!(!r.ledger_changed);
    s.known = true;
    s.offset = COOLDOWN_STORAGE;
    assert_eq!(s.at(10, &low()), none());
    assert_eq!(
        s.policy.ledger().storage_notified,
        Some(StorageNotified::Low)
    );
}

#[test]
fn a_persisted_low_arm_is_kept_across_launches() {
    let ledger = Ledger {
        storage_notified: Some(StorageNotified::Low),
        ..Ledger::default()
    };
    let mut s = Script::with_ledger(ledger);
    s.known = false;
    assert_eq!(s.at(0, &ok()), none());
    s.known = true;
    assert_eq!(s.at(5, &low()), none());
}

#[test]
fn panel_open_drops_without_recording_and_never_delivers_later() {
    let mut s = Script::new();
    s.panel = true;
    let r = s.step(0, &low());
    assert_eq!(summary(&r), one("panelOpen storageLow"));
    // The arm (persisted) changed, nothing else.
    assert!(r.ledger_changed);
    assert!(s.policy.ledger().sent.is_empty());
    assert_eq!(s.policy.ledger().cooldowns.storage_low, None);
    s.panel = false;
    assert_eq!(s.run(5, 600, &low()), none());
}

#[test]
fn app_active_drops_without_recording_and_consumes_the_arm() {
    let mut s = Script::new();
    s.active = true;
    assert_eq!(s.at(0, &low()), one("appActive storageLow"));
    assert!(s.policy.ledger().sent.is_empty());
    assert_eq!(s.policy.ledger().cooldowns.storage_low, None);
    s.active = false;
    assert_eq!(s.run(5, 300, &low()), none());
}

#[test]
fn panel_open_wins_over_app_active() {
    let mut s = Script::new();
    s.panel = true;
    s.active = true;
    assert_eq!(s.at(0, &low()), one("panelOpen storageLow"));
}

#[test]
fn notifications_off_drop_and_record_nothing() {
    let mut s = Script::new();
    s.enabled = false;
    assert_eq!(s.at(0, &full()), one("disabled storageCritical"));
    assert!(s.policy.ledger().sent.is_empty());
    s.enabled = true;
    assert_eq!(s.at(5, &full()), none());
}

#[test]
fn recovery_never_fires() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &full()), one("deliver storageCritical"));
    let mut all = s.run(5, 300, &low());
    all.extend(s.run(305, 600, &ok()));
    assert_eq!(all, none());
}

#[test]
fn a_ledger_time_in_the_future_is_clamped() {
    // The clock moved back 10 days: the cooldown restarts now, one period.
    let mut ledger = Ledger::default();
    ledger.cooldowns.storage_low = Some(W0 + 10 * 86_400);
    let mut s = Script::with_ledger(ledger);
    assert_eq!(s.at(0, &low()), one("cooldown storageLow"));
    assert_eq!(s.policy.ledger().cooldowns.storage_low, Some(W0));
    assert_eq!(s.at(5, &ok()), none());
    assert_eq!(
        s.at(COOLDOWN_STORAGE - 1, &low()),
        one("cooldown storageLow")
    );
    assert_eq!(s.at(COOLDOWN_STORAGE, &ok()), none());
    assert_eq!(
        s.at(COOLDOWN_STORAGE + 1, &low()),
        one("deliver storageLow")
    );
}

#[test]
fn a_missing_reason_value_gives_zero() {
    let mut r = low();
    r.reasons.clear();
    let mut s = Script::new();
    let step = s.step(0, &r);
    assert!(matches!(
        &step.outcomes[0],
        Outcome::Deliver(Event::StorageLow { shown_free: 0 })
    ));
}
