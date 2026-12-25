//! The pure reveal plan (SPEC-0020 §3.4): gate first, then one `lstat` per
//! allowed path, then at most three Finder windows. Nothing here opens,
//! moves or changes a file.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::privacy::{self, AccessContext, Gate};
use crate::storage_scan::MeasuredPath;

/// At most this many Finder windows per reveal.
pub const MAX_WINDOWS: usize = 3;

/// What one `lstat` saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    Missing,
    Symlink,
    Dir,
    /// A regular file (or anything else that is not a directory or a link).
    Other,
}

/// Which folders to open and which items to select in their parent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RevealPlan {
    /// Dot-named directories (`~/.Trash`, `~/.npm`): Finder does not show a
    /// hidden item selected in its parent, so the folder itself is opened.
    pub open_folders: Vec<PathBuf>,
    /// Selected in their parent's window.
    pub select: Vec<PathBuf>,
}

impl RevealPlan {
    /// One window per open folder plus one per distinct parent of `select`.
    pub fn windows(&self) -> usize {
        let parents: HashSet<&Path> = self.select.iter().filter_map(|p| p.parent()).collect();
        self.open_folders.len() + parents.len()
    }

    pub fn paths(&self) -> usize {
        self.open_folders.len() + self.select.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanOutcome {
    Plan(RevealPlan),
    /// No path may be touched now (or none was measured).
    NotScanned,
    /// Every allowed path is gone, a symlink, or outside the home.
    Gone,
}

/// File Explorer shows such an item like any other.
#[cfg(target_os = "windows")]
fn dot_named(_path: &Path) -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
fn dot_named(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.as_encoded_bytes().first() == Some(&b'.'))
}

/// `items` are one category's measured paths from the latest good scan.
/// Every path goes through `privacy::gate(path, ctx)` first; a path that is
/// not `Open` is dropped **without** calling `exists`.
pub fn reveal_plan(
    items: &[MeasuredPath],
    ctx: &AccessContext,
    exists: impl Fn(&Path) -> PathKind,
) -> PlanOutcome {
    let mut allowed: Vec<&MeasuredPath> = items
        .iter()
        .filter(|m| privacy::gate(&m.path, ctx) == Gate::Open)
        .collect();
    if allowed.is_empty() {
        return PlanOutcome::NotScanned;
    }
    // Largest first; stable, so equal sizes keep the catalog order.
    allowed.sort_by_key(|m| std::cmp::Reverse(m.bytes));
    let mut plan = RevealPlan::default();
    let mut windows: HashSet<PathBuf> = HashSet::new();
    let mut seen: HashSet<&Path> = HashSet::new();
    for m in allowed {
        let path = m.path.as_path();
        // Defence in depth: `gate` already skips anything outside the home.
        if !privacy::inside(path, ctx) || !seen.insert(path) {
            continue;
        }
        let kind = exists(path);
        if matches!(kind, PathKind::Missing | PathKind::Symlink) {
            continue;
        }
        let open = kind == PathKind::Dir && dot_named(path);
        let window = if open {
            path.to_path_buf()
        } else {
            match path.parent() {
                Some(p) => p.to_path_buf(),
                None => continue,
            }
        };
        if !windows.contains(&window) {
            if windows.len() >= MAX_WINDOWS {
                continue;
            }
            windows.insert(window);
        }
        if open {
            plan.open_folders.push(path.to_path_buf());
        } else {
            plan.select.push(path.to_path_buf());
        }
    }
    if plan.paths() == 0 {
        PlanOutcome::Gone
    } else {
        PlanOutcome::Plan(plan)
    }
}

/// The real `exists`: one `lstat` (never follows a link).
pub fn lstat_kind(path: &Path) -> PathKind {
    match std::fs::symlink_metadata(path) {
        Err(_) => PathKind::Missing,
        Ok(m) if m.file_type().is_symlink() => PathKind::Symlink,
        Ok(m) if m.is_dir() => PathKind::Dir,
        Ok(_) => PathKind::Other,
    }
}

// The places in them, and what `gate` says about each, are those of macOS.
#[cfg(all(test, target_os = "macos"))]
#[path = "reveal_plan_tests.rs"]
mod tests;

#[cfg(all(test, not(target_os = "macos")))]
#[path = "reveal_plan_other_tests.rs"]
mod tests;
