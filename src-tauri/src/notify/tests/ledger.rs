//! AC-6: the ledger, pure and on disk.

use std::fs;
use std::path::PathBuf;

use super::*;
use crate::atomic_file::tmp_path;
use crate::notify::ledger::{Ledger, LedgerError, StorageNotified, from_json, to_json};
use crate::notify::store::{self, BAD_FILE_NAME, FILE_NAME};
use crate::notify::thresholds::{CAP_WINDOW, COOLDOWN_RUNAWAY};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bb-notify-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

fn sample() -> Ledger {
    let mut l = Ledger {
        sent: vec![W0 - 10],
        storage_notified: Some(StorageNotified::Low),
        ..Ledger::default()
    };
    l.cooldowns.storage_low = Some(W0 - 10);
    l.cooldowns.critical = Some(W0 - 20);
    l.cooldowns
        .runaway
        .insert("exe:/usr/bin/yes".into(), W0 - 30);
    l
}

#[test]
fn exact_default_json_and_round_trip() {
    assert_eq!(
        to_json(&Ledger::default(), W0),
        r#"{"version":1,"sent":[],"storageNotified":null,"cooldowns":{"storageLow":null,"storageCritical":null,"critical":null,"runaway":{}}}"#
    );
    let l = sample();
    assert_eq!(from_json(&to_json(&l, W0)), Ok(l));
    assert_eq!(from_json(r#"{"version":1}"#), Ok(Ledger::default()));
    let critical = from_json(r#"{"version":1,"storageNotified":"critical"}"#).unwrap();
    assert_eq!(critical.storage_notified, Some(StorageNotified::Critical));
}

#[test]
fn pruning_drops_old_entries() {
    let mut l = sample();
    l.sent = vec![W0 - CAP_WINDOW, W0 - CAP_WINDOW + 1];
    l.cooldowns
        .runaway
        .insert("old".into(), W0 - COOLDOWN_RUNAWAY);
    let pruned = from_json(&to_json(&l, W0)).unwrap();
    assert_eq!(pruned.sent, vec![W0 - CAP_WINDOW + 1]);
    assert_eq!(
        pruned.cooldowns.runaway.keys().collect::<Vec<_>>(),
        ["exe:/usr/bin/yes"]
    );
    // Storage and critical cooldowns are kept (a few bytes).
    assert_eq!(pruned.cooldowns.critical, Some(W0 - 20));
}

#[test]
fn bad_files_are_errors() {
    assert_eq!(
        from_json(r#"{"version":2}"#),
        Err(LedgerError::Version(Some(2)))
    );
    assert_eq!(from_json("{}"), Err(LedgerError::Version(None)));
    for bad in [r#"{"version":1,"storageNotified":"x"}"#, "{", "[]"] {
        assert!(from_json(bad).is_err(), "{bad}");
    }
}

#[test]
fn clamp_brings_future_times_to_now() {
    let mut l = sample();
    l.sent.push(W0 + 500);
    l.cooldowns.storage_critical = Some(W0 + 900);
    l.clamp(W0);
    assert!(l.sent.iter().all(|&t| t <= W0));
    assert_eq!(l.cooldowns.storage_critical, Some(W0));
    assert_eq!(l.cooldowns.critical, Some(W0 - 20));
}

#[test]
fn missing_file_is_empty_and_creates_nothing() {
    let dir = temp_dir("missing");
    let (l, path) = store::open(Some(dir.join(FILE_NAME)));
    assert_eq!((l, path), (Ledger::default(), Some(dir.join(FILE_NAME))));
    assert!(names(&dir).is_empty());
    assert_eq!(store::open(None), (Ledger::default(), None));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn corrupt_file_is_moved_aside() {
    let dir = temp_dir("corrupt");
    let path = dir.join(FILE_NAME);
    fs::write(&path, "{").unwrap();
    let (l, kept) = store::open(Some(path.clone()));
    assert_eq!((l, kept), (Ledger::default(), Some(path)));
    assert_eq!(names(&dir), vec![BAD_FILE_NAME.to_owned()]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn save_then_load_leaves_no_tmp() {
    let dir = temp_dir("save");
    let path = dir.join(FILE_NAME);
    let l = sample();
    store::save(&path, &l, W0).unwrap();
    assert_eq!(store::load(&path).unwrap(), l);
    assert!(!tmp_path(&path).exists());
    assert_eq!(names(&dir), vec![FILE_NAME.to_owned()]);
    fs::remove_dir_all(&dir).unwrap();
}
