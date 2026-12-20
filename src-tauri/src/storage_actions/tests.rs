//! SPEC-0020 AC-3 (command inputs and outputs) and AC-4 (ACL).

use std::cell::Cell;
use std::path::Path;

use serde_json::json;

use super::*;
use crate::panel_dto::storage_scan::tests::{HOME, cat, ctx, report};
use crate::privacy::FdaState;
use crate::storage_scan::{CategoryId, CategoryStatus};

#[test]
fn category_accepts_only_known_ids() {
    assert_eq!(
        serde_json::from_str::<CategoryIdDto>("\"trash\"").unwrap(),
        CategoryIdDto::Trash
    );
    for bad in ["\"Trash\"", "\"/Users/x\"", "\"../x\"", "\"\"", "1", "null"] {
        assert!(
            serde_json::from_str::<CategoryIdDto>(bad).is_err(),
            "{bad} must be rejected"
        );
    }
}

#[test]
fn errors_and_ack_serialise_as_words() {
    for (err, word) in [
        (RevealError::NotScanned, "notScanned"),
        (RevealError::Gone, "gone"),
        (RevealError::NotOpened, "notOpened"),
        (RevealError::MainThreadUnavailable, "mainThreadUnavailable"),
    ] {
        assert_eq!(serde_json::to_value(err).unwrap(), word);
    }
    for (outcome, word) in [
        (RescanOutcome::Started, "started"),
        (RescanOutcome::AlreadyRunning, "alreadyRunning"),
        (RescanOutcome::TooSoon, "tooSoon"),
    ] {
        let ack = RescanAck {
            started_at_unix: 42,
            outcome,
        };
        assert_eq!(
            serde_json::to_value(ack).unwrap(),
            json!({"startedAtUnix": 42, "outcome": word})
        );
    }
    assert_eq!(
        RevealError::from(OpenError::MainThreadUnavailable),
        RevealError::MainThreadUnavailable
    );
}

fn never_called(path: &Path) -> PathKind {
    panic!("exists called for {path:?}")
}

#[test]
fn not_scanned_cases_touch_nothing() {
    let c = ctx(FdaState::Granted, true);
    let r = report(
        vec![
            cat(
                CategoryId::Xcode,
                CategoryStatus::Measured,
                9,
                &["Library/Developer/Xcode/DerivedData"],
            ),
            cat(CategoryId::Trash, CategoryStatus::Blocked, 0, &[".Trash"]),
        ],
        Some(2),
    );
    let ns = |fixture, report, id, ctx| plan_for(fixture, report, id, ctx, never_called);
    // No result.
    assert_eq!(
        ns(false, None, CategoryIdDto::Xcode, Some(&c)),
        PlanOutcome::NotScanned
    );
    // Absent from the result, blocked there, or the count-only row.
    assert_eq!(
        ns(false, Some(&r), CategoryIdDto::Docker, Some(&c)),
        PlanOutcome::NotScanned
    );
    assert_eq!(
        ns(false, Some(&r), CategoryIdDto::Trash, Some(&c)),
        PlanOutcome::NotScanned
    );
    assert_eq!(
        ns(false, Some(&r), CategoryIdDto::LocalSnapshots, Some(&c)),
        PlanOutcome::NotScanned
    );
    // No context.
    assert_eq!(
        ns(false, Some(&r), CategoryIdDto::Xcode, None),
        PlanOutcome::NotScanned
    );
    // Fixture mode: never a real Finder action.
    assert_eq!(
        ns(true, Some(&r), CategoryIdDto::Xcode, Some(&c)),
        PlanOutcome::NotScanned
    );
}

#[test]
fn measured_category_gets_a_plan() {
    let c = ctx(FdaState::Denied, false);
    let r = report(
        vec![cat(
            CategoryId::Xcode,
            CategoryStatus::Partial,
            9,
            &["Library/Developer/Xcode/DerivedData"],
        )],
        None,
    );
    let got = plan_for(false, Some(&r), CategoryIdDto::Xcode, Some(&c), |_| {
        PathKind::Dir
    });
    let PlanOutcome::Plan(plan) = got else {
        panic!("{got:?}")
    };
    assert_eq!(
        plan.select,
        [Path::new(HOME).join("Library/Developer/Xcode/DerivedData")]
    );
}

#[test]
fn fixture_rescan_sends_nothing() {
    let sent = Cell::new(0);
    let request = || {
        sent.set(sent.get() + 1);
        RescanOutcome::Started
    };
    assert_eq!(rescan_outcome(true, request), RescanOutcome::TooSoon);
    assert_eq!(sent.get(), 0);
    assert_eq!(
        rescan_outcome(false, || {
            sent.set(sent.get() + 1);
            RescanOutcome::AlreadyRunning
        }),
        RescanOutcome::AlreadyRunning
    );
    assert_eq!(sent.get(), 1);
}

/// AC-3: the reveal command takes no `String`/`PathBuf` argument.
#[test]
fn reveal_signature_has_no_path_argument() {
    let src = include_str!("mod.rs");
    let start = src.find("pub fn reveal_in_finder(").unwrap();
    let sig = &src[start..start + src[start..].find(')').unwrap()];
    assert!(sig.contains("category: CategoryIdDto"), "{sig}");
    for banned in ["String", "PathBuf", "&str", "Path"] {
        assert!(!sig.contains(banned), "{banned} in {sig}");
    }
}

/// AC-4: both commands are in the app manifest and the panel capability,
/// not in the Settings or onboarding windows'.
#[test]
fn acl_lists_commands() {
    let build = include_str!("../../build.rs");
    let main = include_str!("../../capabilities/main.json");
    let settings = include_str!("../../capabilities/settings.json");
    let onboarding = include_str!("../../capabilities/onboarding.json");
    for (command, permission) in [
        ("reveal_in_finder", "allow-reveal-in-finder"),
        ("rescan_storage", "allow-rescan-storage"),
    ] {
        assert!(build.contains(&format!("\"{command}\"")), "{command}");
        assert!(main.contains(&format!("\"{permission}\"")), "{permission}");
        assert!(!settings.contains(permission), "{permission}");
        assert!(!onboarding.contains(permission), "{permission}");
    }
}
