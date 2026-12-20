//! SPEC-0020 AC-2: the pure reveal plan, table-style, with a recording mock
//! `exists`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::privacy::FdaState;

const HOME: &str = "/Users/u";

fn ctx(fda: FdaState, scan_downloads: bool) -> AccessContext {
    privacy::access_context(Path::new(HOME), fda, scan_downloads, false, None)
}

fn p(rel: &str) -> PathBuf {
    Path::new(HOME).join(rel)
}

fn item(rel: &str, bytes: u64) -> MeasuredPath {
    MeasuredPath {
        path: if rel.starts_with('/') {
            PathBuf::from(rel)
        } else {
            p(rel)
        },
        bytes,
    }
}

/// A fake file system: listed paths have their kind, everything else is
/// missing. Records every call.
struct Fs {
    kinds: HashMap<PathBuf, PathKind>,
    calls: RefCell<Vec<PathBuf>>,
}

impl Fs {
    fn new(entries: &[(&str, PathKind)]) -> Self {
        Self {
            kinds: entries.iter().map(|(r, k)| (p(r), *k)).collect(),
            calls: RefCell::new(Vec::new()),
        }
    }
    fn exists(&self) -> impl Fn(&Path) -> PathKind + '_ {
        |path| {
            self.calls.borrow_mut().push(path.to_path_buf());
            self.kinds.get(path).copied().unwrap_or(PathKind::Missing)
        }
    }
}

fn plan(outcome: PlanOutcome) -> RevealPlan {
    match outcome {
        PlanOutcome::Plan(plan) => plan,
        other => panic!("expected a plan, got {other:?}"),
    }
}

#[test]
fn dot_folders_are_opened_largest_first() {
    use PathKind::Dir;
    let fs = Fs::new(&[
        (".npm", Dir),
        (".cargo/registry", Dir),
        ("Library/Caches/Yarn", Dir),
    ]);
    let items = [
        item("Library/Caches/Yarn", 1),
        item(".npm", 30),
        item(".cargo/registry", 20),
    ];
    let got = plan(reveal_plan(
        &items,
        &ctx(FdaState::Denied, false),
        fs.exists(),
    ));
    assert_eq!(got.open_folders, [p(".npm")]);
    // `registry` is not dot-named: selected in `.cargo`.
    assert_eq!(got.select, [p(".cargo/registry"), p("Library/Caches/Yarn")]);
    assert_eq!(got.windows(), 3);
}

#[test]
fn trash_is_opened_with_fda() {
    let fs = Fs::new(&[(".Trash", PathKind::Dir)]);
    let got = plan(reveal_plan(
        &[item(".Trash", 5)],
        &ctx(FdaState::Granted, false),
        fs.exists(),
    ));
    assert_eq!(got.open_folders, [p(".Trash")]);
    assert!(got.select.is_empty());
}

#[test]
fn same_parent_is_one_window() {
    use PathKind::Dir;
    let fs = Fs::new(&[
        ("Library/Developer/Xcode/DerivedData", Dir),
        ("Library/Developer/Xcode/Archives", Dir),
    ]);
    let items = [
        item("Library/Developer/Xcode/Archives", 2),
        item("Library/Developer/Xcode/DerivedData", 9),
    ];
    let got = plan(reveal_plan(
        &items,
        &ctx(FdaState::Denied, false),
        fs.exists(),
    ));
    assert_eq!(
        got.select,
        [
            p("Library/Developer/Xcode/DerivedData"),
            p("Library/Developer/Xcode/Archives")
        ]
    );
    assert_eq!(got.windows(), 1);
}

#[test]
fn forty_projects_reveal_the_three_largest() {
    let rels: Vec<String> = (0..40)
        .map(|i| format!("code/p{i:02}/node_modules"))
        .collect();
    let entries: Vec<(&str, PathKind)> = rels.iter().map(|r| (r.as_str(), PathKind::Dir)).collect();
    let fs = Fs::new(&entries);
    let items: Vec<MeasuredPath> = rels
        .iter()
        .enumerate()
        .map(|(i, r)| item(r, i as u64))
        .collect();
    let got = plan(reveal_plan(
        &items,
        &ctx(FdaState::Denied, false),
        fs.exists(),
    ));
    assert_eq!(
        got.select,
        [
            p("code/p39/node_modules"),
            p("code/p38/node_modules"),
            p("code/p37/node_modules")
        ]
    );
    assert_eq!(got.windows(), MAX_WINDOWS);
}

#[test]
fn symlink_missing_and_outside_home_are_dropped() {
    let fs = Fs::new(&[
        ("Library/Caches", PathKind::Symlink),
        ("go/pkg/mod", PathKind::Dir),
    ]);
    let items = [
        item("Library/Caches", 9),
        item(".gradle/caches", 8),
        item("/Volumes/Ext/x", 7),
        item("go/pkg/mod", 1),
    ];
    let got = plan(reveal_plan(
        &items,
        &ctx(FdaState::Denied, false),
        fs.exists(),
    ));
    assert_eq!(got.select, [p("go/pkg/mod")]);
    assert!(
        !fs.calls.borrow().contains(&PathBuf::from("/Volumes/Ext/x")),
        "outside the home is never touched"
    );
}

#[test]
fn nothing_left_after_exists_is_gone() {
    let fs = Fs::new(&[("Library/Caches", PathKind::Symlink)]);
    let items = [item("Library/Caches", 9), item(".npm", 1)];
    assert_eq!(
        reveal_plan(&items, &ctx(FdaState::Denied, false), fs.exists()),
        PlanOutcome::Gone
    );
    assert_eq!(
        reveal_plan(&[], &ctx(FdaState::Denied, false), fs.exists()),
        PlanOutcome::NotScanned
    );
}

/// Gate before touch: without FDA and the Downloads opt-in, the cached
/// Docker, Downloads and Trash paths are never `lstat`ed.
#[test]
fn gated_paths_are_never_touched() {
    use PathKind::Dir;
    let docker = "Library/Containers/com.docker.docker/Data/vms";
    let fs = Fs::new(&[(docker, Dir), ("Downloads", Dir), (".Trash", Dir)]);
    let items = [item(docker, 40), item("Downloads", 30), item(".Trash", 12)];
    assert_eq!(
        reveal_plan(&items, &ctx(FdaState::Denied, false), fs.exists()),
        PlanOutcome::NotScanned
    );
    assert!(fs.calls.borrow().is_empty(), "{:?}", fs.calls.borrow());

    let got = plan(reveal_plan(
        &items,
        &ctx(FdaState::Granted, true),
        fs.exists(),
    ));
    assert_eq!(fs.calls.borrow().len(), 3);
    assert_eq!(got.select, [p(docker), p("Downloads")]);
    assert_eq!(got.open_folders, [p(".Trash")]);
}

#[test]
fn a_file_is_selected_even_when_dot_named() {
    let fs = Fs::new(&[(".hidden.raw", PathKind::Other)]);
    let got = plan(reveal_plan(
        &[item(".hidden.raw", 1)],
        &ctx(FdaState::Denied, false),
        fs.exists(),
    ));
    assert_eq!(got.select, [p(".hidden.raw")]);
}

#[test]
fn lstat_kind_reads_without_following() {
    let dir = std::env::temp_dir().join(format!("bb-reveal-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("f");
    std::fs::write(&file, b"x").unwrap();
    let link = dir.join("l");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    assert_eq!(lstat_kind(&dir), PathKind::Dir);
    assert_eq!(lstat_kind(&file), PathKind::Other);
    assert_eq!(lstat_kind(&link), PathKind::Symlink);
    assert_eq!(lstat_kind(&dir.join("missing")), PathKind::Missing);
    std::fs::remove_dir_all(&dir).unwrap();
}
