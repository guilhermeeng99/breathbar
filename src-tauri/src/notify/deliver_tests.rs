//! SPEC-0015 AC-13a: `delivery_mode`.

use std::path::PathBuf;

use super::*;

fn real() -> Option<PathBuf> {
    Some(PathBuf::from("/real/notify-state.json"))
}

fn scratch() -> Option<PathBuf> {
    Some(PathBuf::from("/scratch/notify-state.json"))
}

fn choice(mode: DeliveryMode, path: Option<PathBuf>, warn: bool) -> ModeChoice {
    ModeChoice {
        mode,
        path,
        live_without_state: warn,
    }
}

#[test]
fn release_is_live_at_the_real_path() {
    let c = delivery_mode(false, false, false, None, real());
    assert_eq!(c, choice(DeliveryMode::Live, real(), false));
}

#[test]
fn tauri_dev_is_a_dry_run_in_memory() {
    let c = delivery_mode(true, true, true, None, real());
    assert_eq!(c, choice(DeliveryMode::DryRun, None, false));
    let c = delivery_mode(true, true, true, scratch(), real());
    assert_eq!(c.mode, DeliveryMode::DryRun);
}

#[test]
fn debug_bundles_need_both_variables() {
    // Nothing set: dry run, ledger in memory, never the real file.
    let c = delivery_mode(true, false, false, None, real());
    assert_eq!(c, choice(DeliveryMode::DryRun, None, false));
    // LIVE=1 only: dry run plus the warning.
    let c = delivery_mode(true, false, true, None, real());
    assert_eq!(c, choice(DeliveryMode::DryRun, None, true));
    // Both: live at the given path.
    let c = delivery_mode(true, false, true, scratch(), real());
    assert_eq!(c, choice(DeliveryMode::Live, scratch(), false));
    // A state path only: dry run at that path.
    let c = delivery_mode(true, false, false, scratch(), real());
    assert_eq!(c, choice(DeliveryMode::DryRun, scratch(), false));
}

/// SPEC-0035 §3.1: the first epoch only starts the count.
#[test]
fn a_new_epoch_is_noted_once() {
    let mut notifier = Notifier {
        policy: NotifyPolicy::new(Default::default()),
        path: None,
        mode: DeliveryMode::DryRun,
        epoch: None,
    };
    for epoch in [0, 0, 3] {
        notifier.note_epoch(epoch);
        assert_eq!(notifier.epoch, Some(epoch));
    }
}
