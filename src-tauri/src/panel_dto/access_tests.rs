//! SPEC-0019 AC-6 (`AccessDto` JSON) and AC-19 (debug override, UI side).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;
use crate::privacy::{BlockedPlace, FakeFda};

const HOME: &str = "/Users/u";

fn place(
    category: CategoryId,
    part: Option<PartId>,
    rel: &str,
    reason: BlockReason,
) -> BlockedPlace {
    BlockedPlace {
        category,
        part,
        root: Path::new(HOME).join(rel),
        reason,
    }
}

fn state(blocked: Option<Vec<BlockedPlace>>) -> AccessState {
    AccessState {
        fda: FdaState::Denied,
        blocked,
        scan_home: Some(PathBuf::from(HOME)),
        ..AccessState::default()
    }
}

#[test]
fn json_keys_and_values() {
    let mut s = state(Some(vec![
        place(
            CategoryId::Trash,
            None,
            ".Trash",
            BlockReason::FullDiskAccess,
        ),
        place(
            CategoryId::MailMessages,
            Some(PartId::MailData),
            "Library/Mail",
            BlockReason::FullDiskAccess,
        ),
        place(
            CategoryId::Downloads,
            None,
            "Downloads",
            BlockReason::DownloadsNotAllowed,
        ),
    ]));
    s.awaiting_grant = true;
    let dto = build_access(&s);
    let v = serde_json::to_value(&dto).unwrap();
    let Value::Object(map) = &v else {
        panic!("not an object")
    };
    let mut keys: Vec<&str> = map.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["awaitingGrant", "blockedCount", "fda", "places", "scanned"]
    );
    assert_eq!(v["fda"], "denied");
    assert_eq!(v["awaitingGrant"], json!(true));
    assert_eq!(v["scanned"], json!(true));
    assert_eq!(v["blockedCount"], json!(3));
    assert_eq!(
        v["places"][1],
        json!({
            "category": "mailMessages",
            "part": "mailData",
            "displayPath": if cfg!(target_os = "windows") {
                r"/Users/u\Library/Mail"
            } else {
                "~/Library/Mail"
            },
            "reason": "fullDiskAccess"
        })
    );
    assert_eq!(v["places"][0]["part"], Value::Null);
    assert_eq!(v["places"][2]["reason"], "downloadsNotAllowed");
    // Round trip.
    let back: AccessDto = serde_json::from_value(v).unwrap();
    assert_eq!(back, dto);
}

#[test]
fn fda_words_only() {
    for (fda, word) in [
        (FdaState::Granted, "granted"),
        (FdaState::Denied, "denied"),
        (FdaState::Unknown, "unknown"),
    ] {
        assert_eq!(serde_json::to_value(fda).unwrap(), word);
    }
    assert!(serde_json::from_str::<FdaState>("\"missing\"").is_err());
    assert!(serde_json::from_str::<BlockReason>("\"system\"").is_ok());
}

/// SPEC-0034 §3.8: Windows has no `~`.
#[cfg(target_os = "windows")]
#[test]
fn display_path_is_the_whole_path_on_windows() {
    let home = Some(Path::new(r"C:\Users\u"));
    for path in [r"C:\Users\u", r"C:\Users\u\Downloads", r"C:\Windows.old"] {
        assert_eq!(display_path(Path::new(path), home), path);
    }
}

#[cfg(not(target_os = "windows"))]
#[test]
fn display_path_replaces_only_the_home_prefix() {
    let home = Some(Path::new(HOME));
    assert_eq!(display_path(Path::new("/Users/u"), home), "~");
    assert_eq!(
        display_path(Path::new("/Users/u/Library/Mail"), home),
        "~/Library/Mail"
    );
    // Component-wise: a sibling with the same prefix is not the home.
    assert_eq!(display_path(Path::new("/Users/ux/a"), home), "/Users/ux/a");
    assert_eq!(display_path(Path::new("/Volumes/X"), home), "/Volumes/X");
    // "~" inside the path is not touched.
    assert_eq!(display_path(Path::new("/Users/u/a~b"), home), "~/a~b");
    assert_eq!(display_path(Path::new("/Users/u/x"), None), "/Users/u/x");
}

#[test]
fn at_most_twenty_places_but_all_counted() {
    let many = (0..25)
        .map(|i| {
            place(
                CategoryId::AppCaches,
                None,
                &format!("p{i}"),
                BlockReason::System,
            )
        })
        .collect();
    let dto = build_access(&state(Some(many)));
    assert_eq!(dto.places.len(), MAX_PLACES);
    assert_eq!(dto.blocked_count, 25);
    let last = if cfg!(target_os = "windows") {
        r"/Users/u\p19"
    } else {
        "~/p19"
    };
    assert_eq!(dto.places[19].display_path, last);
}

#[test]
fn not_scanned_until_the_first_scan() {
    let dto = build_access(&state(None));
    assert!(!dto.scanned);
    assert!(dto.places.is_empty());
    assert_eq!(dto.blocked_count, 0);
    assert!(build_access(&state(Some(vec![]))).scanned);
}

/// AC-19: for each fake and each real probe value, the UI shows the fake;
/// without a fake, the real value.
#[test]
fn ui_follows_the_debug_fake() {
    let all = [FdaState::Granted, FdaState::Denied, FdaState::Unknown];
    for real in all {
        let mut s = state(None);
        s.fda = real;
        assert_eq!(build_access(&s).fda, real);
        for fake in all {
            for fixture_home in [false, true] {
                s.fake = Some(FakeFda {
                    value: fake,
                    fixture_home,
                });
                assert_eq!(build_access(&s).fda, fake, "{real:?} {fake:?}");
            }
        }
    }
}
