//! SPEC-0020 AC-2 and SPEC-0034 §3.8 on Windows and Linux, with their places.

use std::cell::RefCell;

use super::*;
use crate::privacy::FdaState;

fn home() -> PathBuf {
    let home = if cfg!(target_os = "windows") {
        r"C:\Users\nobody-bb"
    } else {
        "/home/nobody-bb"
    };
    home.into()
}

fn p(rel: &str) -> PathBuf {
    home().join(rel.split('/').collect::<PathBuf>())
}

fn ctx(downloads: bool) -> AccessContext {
    privacy::access_context(&home(), FdaState::Granted, downloads, false, None)
}

fn item(path: PathBuf, bytes: u64) -> MeasuredPath {
    MeasuredPath { path, bytes }
}

fn plan(outcome: PlanOutcome) -> RevealPlan {
    match outcome {
        PlanOutcome::Plan(plan) => plan,
        other => panic!("expected a plan, got {other:?}"),
    }
}

/// Only Linux hides such folders, so only there they are opened themselves.
#[test]
fn dot_folders() {
    let items = [item(p(".npm"), 30), item(p(".cargo/registry"), 20)];
    let got = plan(reveal_plan(&items, &ctx(false), |_| PathKind::Dir));
    if cfg!(target_os = "windows") {
        assert_eq!(got.open_folders, [] as [PathBuf; 0]);
        assert_eq!(got.select, [p(".npm"), p(".cargo/registry")]);
    } else {
        assert_eq!(got.open_folders, [p(".npm")]);
        assert_eq!(got.select, [p(".cargo/registry")]);
    }
    assert_eq!(got.windows(), 2);
}

#[test]
fn three_windows_at_most_and_one_per_folder() {
    let mut items: Vec<_> = (0..40)
        .map(|i| item(p(&format!("code/p{i:02}/node_modules")), i))
        .collect();
    let got = plan(reveal_plan(&items, &ctx(false), |_| PathKind::Dir));
    let want = ["p39", "p38", "p37"].map(|n| p(&format!("code/{n}/node_modules")));
    assert_eq!(got.select, want);
    assert_eq!(got.windows(), MAX_WINDOWS);
    items = vec![item(p("a/x"), 1), item(p("a/y"), 2)];
    let got = plan(reveal_plan(&items, &ctx(false), |_| PathKind::Dir));
    assert_eq!((got.select.len(), got.windows()), (2, 1));
}

/// The gate comes before any look at the disk.
#[test]
fn refused_paths_are_never_touched() {
    let calls = RefCell::new(Vec::new());
    let look = |path: &Path| {
        calls.borrow_mut().push(path.to_path_buf());
        PathKind::Dir
    };
    let elsewhere = if cfg!(target_os = "windows") {
        r"D:\big"
    } else {
        "/mnt/big"
    };
    let items = [
        item(p("Downloads"), 40),
        item(p("Documents/x"), 30),
        item(elsewhere.into(), 20),
    ];
    let got = reveal_plan(&items, &ctx(false), look);
    assert_eq!(got, PlanOutcome::NotScanned);
    assert!(calls.borrow().is_empty(), "{:?}", calls.borrow());
    let got = plan(reveal_plan(&items, &ctx(true), look));
    assert_eq!(got.select, [p("Downloads")]);
    assert_eq!(*calls.borrow(), [p("Downloads")]);
}

#[test]
fn links_and_missing_folders_are_gone() {
    let items = [item(p("a/link"), 2), item(p("a/missing"), 1)];
    let look = |path: &Path| match path.ends_with("link") {
        true => PathKind::Symlink,
        false => PathKind::Missing,
    };
    assert_eq!(reveal_plan(&items, &ctx(false), look), PlanOutcome::Gone);
    assert_eq!(lstat_kind(&p("missing")), PathKind::Missing);
    assert_eq!(lstat_kind(&std::env::temp_dir()), PathKind::Dir);
}
