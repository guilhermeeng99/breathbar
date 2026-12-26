//! One scan over the catalog (SPEC-0018 §3.5–§3.7): categories in catalog
//! order, statuses, parts, measured paths, one `BlockedPlace` per unit, and
//! the budget's `Partial`/`Skipped` rules. No `AppState` here.

use std::path::PathBuf;

use super::catalog::{self, Unit};
use super::node_modules;
use super::tally::Sums;
use super::walk::{Limits, RootOutcome, Stop, Walker};
use super::{CategoryId, CategoryResult, CategoryStatus, MeasuredPath};
use crate::privacy::{AccessContext, BlockReason, BlockedPlace};

#[derive(Clone, Copy, Debug)]
pub struct ScanOptions {
    /// SPEC-0019's `scanNodeModules` (or the debug override).
    pub node_modules: bool,
    /// Launch Services knows `com.docker.docker`.
    pub docker_installed: bool,
    pub limits: Limits,
}

#[derive(Debug)]
pub struct ScanOutput {
    pub categories: Vec<CategoryResult>,
    pub blocked: Vec<BlockedPlace>,
    /// `classify_root_errno` said `DownloadsDenied`.
    pub downloads_denied: bool,
    pub mounts_skipped: u32,
    /// Every path the walker passed to `root_dev`/`read` (AC-4, AC-5).
    #[cfg(test)]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub attempted: Vec<PathBuf>,
}

/// Collects the per-unit `BlockedPlace`s.
struct Blocked<'a> {
    list: &'a mut Vec<BlockedPlace>,
    downloads_denied: &'a mut bool,
}

impl Blocked<'_> {
    fn note(&mut self, unit: &Unit, root: PathBuf, reason: BlockReason) {
        if reason == BlockReason::DownloadsDenied {
            *self.downloads_denied = true;
        }
        let seen = self
            .list
            .iter()
            .any(|p| p.category == unit.category && p.part == unit.part);
        if !seen {
            self.list.push(BlockedPlace {
                category: unit.category,
                part: unit.part,
                root,
                reason,
            });
        }
    }
}

fn result(id: CategoryId, status: CategoryStatus) -> CategoryResult {
    CategoryResult {
        id,
        status,
        bytes: 0,
        unreadable_dirs: 0,
        blocked_reason: None,
        parts: Vec::new(),
        node_modules_dirs: 0,
        paths: Vec::new(),
    }
}

/// Runs every category of the catalog with `ctx`.
pub fn scan(ctx: &AccessContext, opts: &ScanOptions) -> ScanOutput {
    let mut w = Walker::new(ctx, opts.limits);
    let mut categories = Vec::new();
    let mut list = Vec::new();
    let mut downloads_denied = false;
    let mut exhausted = false;
    for id in catalog::categories() {
        if (id == CategoryId::NodeModules && !opts.node_modules)
            || (id == CategoryId::Docker && !opts.docker_installed)
        {
            continue;
        }
        if exhausted {
            if present(&mut w, id) {
                categories.push(result(id, CategoryStatus::Skipped));
            }
            continue;
        }
        let mut blocked = Blocked {
            list: &mut list,
            downloads_denied: &mut downloads_denied,
        };
        let (res, scan_stop) = if id == CategoryId::NodeModules {
            search_node_modules(&mut w)
        } else {
            measure(&mut w, id, &mut blocked)
        };
        exhausted |= scan_stop;
        if let Some(r) = res {
            log::debug!("scan: {:?} {:?} {} B", r.id, r.status, r.bytes);
            categories.push(r);
        }
    }
    ScanOutput {
        categories,
        blocked: list,
        downloads_denied,
        mounts_skipped: w.tally.mounts_skipped,
        #[cfg(test)]
        attempted: w.io.attempted,
    }
}

/// After the budget ran out: whether a category would not be absent (any root
/// blocked by `gate` or an existing directory). Only `gate` + the no-follow `root_dev`.
fn present(w: &mut Walker, id: CategoryId) -> bool {
    if id == CategoryId::NodeModules {
        return true;
    }
    let home = w.ctx.home.clone();
    catalog::roots(id, None, &home).iter().any(|r| {
        !matches!(
            w.check_root(r, &mut Sums::default()),
            Err(RootOutcome::Missing)
        )
    })
}

/// One catalog category; `None` when absent. The flag says the scan-wide
/// budget ran out inside it.
fn measure(
    w: &mut Walker,
    id: CategoryId,
    blocked: &mut Blocked,
) -> (Option<CategoryResult>, bool) {
    let home = w.ctx.home.clone();
    let multi = catalog::is_multi_part(id);
    let mut sums = Sums::default();
    let mut res = result(id, CategoryStatus::Measured);
    let (mut any_read, mut blocked_roots, mut first_reason) = (false, 0u32, None);
    let (mut partial, mut scan_stop) = (false, false);
    'units: for unit in catalog::units(id) {
        let carve = catalog::carve_outs(unit, &home);
        let mut roots = Vec::new();
        for r in unit.roots {
            roots.extend(w.expand(r));
            #[cfg(not(target_os = "macos"))]
            note_refused(w, id);
        }
        let part_before = sums.bytes;
        for root in roots {
            let before = sums.bytes;
            match w.walk_root(&root, &carve, &mut sums) {
                RootOutcome::Missing => {
                    #[cfg(not(target_os = "macos"))]
                    note_refused(w, id);
                }
                RootOutcome::Blocked(reason) => {
                    blocked_roots += 1;
                    first_reason.get_or_insert(reason);
                    blocked.note(unit, root, reason);
                }
                RootOutcome::Read(stop) => {
                    any_read = true;
                    res.paths.push(MeasuredPath {
                        path: root,
                        bytes: sums.bytes - before,
                    });
                    if let Some(stop) = stop {
                        partial = true;
                        scan_stop = stop == Stop::Scan;
                        if multi {
                            push_part(&mut res, unit, sums.bytes - part_before);
                        }
                        break 'units;
                    }
                }
            }
        }
        if multi {
            push_part(&mut res, unit, sums.bytes - part_before);
        }
    }
    if !any_read && blocked_roots == 0 {
        return (None, scan_stop);
    }
    res.unreadable_dirs = sums.unreadable_dirs;
    if !any_read {
        res.status = CategoryStatus::Blocked;
        res.blocked_reason = first_reason;
        res.paths.clear();
        return (Some(res), scan_stop);
    }
    res.bytes = sums.bytes;
    if partial || blocked_roots > 0 || sums.link_overflow {
        res.status = CategoryStatus::Partial;
    }
    (Some(res), scan_stop)
}

/// A root that is there and does not open gives no row off macOS (SPEC-0034
/// §3.6), so this line is the only trace of it. No path in it.
#[cfg(not(target_os = "macos"))]
fn note_refused(w: &mut Walker, id: CategoryId) {
    if let Some(code) = w.io.take_refused() {
        log::debug!("scan: a place of {id:?} did not open (code {code})");
    }
}

fn push_part(res: &mut CategoryResult, unit: &Unit, bytes: u64) {
    if let (Some(part), true) = (unit.part, bytes > 0) {
        res.parts.push((part, bytes));
    }
}

fn search_node_modules(w: &mut Walker) -> (Option<CategoryResult>, bool) {
    let mut sums = Sums::default();
    let found = node_modules::search(w, &mut sums);
    let mut res = result(CategoryId::NodeModules, CategoryStatus::Measured);
    if found.partial || found.scan_stop || sums.link_overflow {
        res.status = CategoryStatus::Partial;
    }
    res.bytes = sums.bytes;
    res.unreadable_dirs = sums.unreadable_dirs;
    res.node_modules_dirs = found.dirs;
    res.paths = found.paths;
    (Some(res), found.scan_stop)
}
