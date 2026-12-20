//! The scan cache (SPEC-0018 §3.9): `storage-scan.json` next to the settings,
//! ids and byte counts only (NFR-4). An unreadable file is moved to
//! `storage-scan.bad.json`. The only file in `storage_scan/` that writes.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::catalog::{self, Root};
use super::walk::{self, DirReader};
use super::{CategoryId, CategoryStatus, MeasuredPath, PartId, ScanReport};
use crate::atomic_file;
use crate::privacy::{AccessContext, BlockReason, BlockedPlace, FdaState};

pub const FILE_NAME: &str = "storage-scan.json";
pub const BAD_FILE_NAME: &str = "storage-scan.bad.json";
const VERSION: u32 = 1;

/// One refused catalog unit of the cached scan, ids only (NFR-4): the root is
/// rebuilt from the catalog on load (SPEC-0019 code review fix), so the
/// "Places I can't see" row survives a relaunch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedUnit {
    pub category: CategoryId,
    pub part: Option<PartId>,
    pub reason: BlockReason,
}

/// What the cache file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cached {
    pub report: ScanReport,
    /// `None`: a file written before SPEC-0019's code review fix.
    pub blocked: Option<Vec<BlockedUnit>>,
}

#[derive(Serialize)]
struct FileOut<'a> {
    version: u32,
    report: &'a ScanReport,
    blocked: &'a [BlockedUnit],
}

#[derive(Deserialize)]
struct FileIn {
    version: u32,
    report: Option<serde_json::Value>,
    #[serde(default)]
    blocked: Option<serde_json::Value>,
}

#[derive(Debug)]
pub enum CacheError {
    Json(String),
    Version(u32),
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "bad JSON ({e})"),
            Self::Version(v) => write!(f, "unknown version {v}"),
        }
    }
}

pub fn to_json(report: &ScanReport, blocked: &[BlockedUnit]) -> String {
    serde_json::to_string(&FileOut {
        version: VERSION,
        report,
        blocked,
    })
    .expect("a ScanReport always serialises")
}

/// Unknown ids or statuses, `version` ≠ 1 or bad JSON are errors.
pub fn from_json(text: &str) -> Result<Cached, CacheError> {
    let file: FileIn = serde_json::from_str(text).map_err(|e| CacheError::Json(e.to_string()))?;
    if file.version != VERSION {
        return Err(CacheError::Version(file.version));
    }
    let json = |e: serde_json::Error| CacheError::Json(e.to_string());
    let report = file
        .report
        .ok_or_else(|| CacheError::Json("no report".into()))?;
    let blocked = match file.blocked {
        Some(v) => Some(serde_json::from_value(v).map_err(json)?),
        None => None,
    };
    Ok(Cached {
        report: serde_json::from_value(report).map_err(json)?,
        blocked,
    })
}

/// The ids of a scan's blocked places (what the cache keeps).
pub fn blocked_units(places: &[BlockedPlace]) -> Vec<BlockedUnit> {
    places
        .iter()
        .map(|p| BlockedUnit {
            category: p.category,
            part: p.part,
            reason: p.reason,
        })
        .collect()
}

/// Cached units back as `BlockedPlace`s below `home`: the unit's first
/// catalog root (the `*DeviceSupport` glob shows as its Xcode folder). Units
/// the catalog no longer has are dropped.
pub fn blocked_places(units: &[BlockedUnit], home: &Path) -> Vec<BlockedPlace> {
    units
        .iter()
        .filter_map(|u| {
            let unit = catalog::units(u.category).find(|c| c.part == u.part)?;
            let root = match unit.roots.first()? {
                Root::Fixed(rel) => home.join(rel),
                Root::DeviceSupportGlob => home.join(catalog::XCODE_DIR),
            };
            Some(BlockedPlace {
                category: u.category,
                part: u.part,
                root,
                reason: u.reason,
            })
        })
        .collect()
}

/// The cached report, or `None` (missing file, I/O error, or a bad file that
/// was moved aside; each logged).
pub fn load(path: &Path) -> Option<Cached> {
    let text = match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
        Err(e) => {
            log::error!("scan: cache not readable ({e})");
            return None;
        }
    };
    match from_json(&text) {
        Ok(r) => Some(r),
        Err(e) => {
            let bad = path.with_file_name(BAD_FILE_NAME);
            if let Err(rename) = fs::rename(path, &bad) {
                log::error!("scan: could not move the unreadable cache aside: {rename}");
            }
            log::error!("scan: cache unreadable ({e}), moved aside");
            None
        }
    }
}

/// Atomic (`atomic_file::write_atomic`): `<file>.tmp`, `sync_all`, rename
/// over the real file.
pub fn save(path: &Path, report: &ScanReport, blocked: &[BlockedUnit]) -> io::Result<()> {
    atomic_file::write_atomic(path, to_json(report, blocked).as_bytes())
}

/// Gives a loaded report its measured paths back (so SPEC-0020 can reveal a
/// cached category): the catalog roots of each `Measured`/`Partial` category
/// except `nodeModules`, each with its part's bytes (or the category's). An
/// ordering hint; exact per-path bytes return with the next scan.
pub fn rebuild_paths(report: &mut ScanReport, home: &Path) {
    let mut device_support: Option<Vec<PathBuf>> = None;
    for cat in &mut report.categories {
        cat.paths.clear();
        if cat.id == CategoryId::NodeModules
            || !matches!(
                cat.status,
                CategoryStatus::Measured | CategoryStatus::Partial
            )
        {
            continue;
        }
        let multi = catalog::is_multi_part(cat.id);
        for unit in catalog::units(cat.id) {
            let bytes = if multi {
                match cat.parts.iter().find(|(p, _)| Some(*p) == unit.part) {
                    Some((_, b)) => *b,
                    None => continue,
                }
            } else {
                cat.bytes
            };
            for root in unit.roots {
                let paths = match root {
                    Root::Fixed(rel) => vec![home.join(rel)],
                    Root::DeviceSupportGlob => device_support
                        .get_or_insert_with(|| device_support_dirs(home))
                        .clone(),
                };
                cat.paths
                    .extend(paths.into_iter().map(|path| MeasuredPath { path, bytes }));
            }
        }
    }
}

/// The `*DeviceSupport` folders, read like the scanner reads them: behind
/// `gate` and with no symlink followed below the home.
fn device_support_dirs(home: &Path) -> Vec<PathBuf> {
    let ctx = AccessContext {
        home: home.to_path_buf(),
        fda: FdaState::Unknown,
        scan_downloads: false,
        downloads_denied: false,
    };
    walk::device_support_dirs(&mut DirReader::new(home), &ctx)
}

/// `<app data>/storage-scan.json`, or the debug override.
pub fn path(
    app_data_dir: Result<PathBuf, String>,
    debug_override: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(p) = debug_override {
        log::info!("scan: cache path overridden by BREATHBAR_SCAN_CACHE");
        return Some(p);
    }
    match app_data_dir {
        Ok(dir) => Some(dir.join(FILE_NAME)),
        Err(e) => {
            log::error!("scan: no app data folder ({e}), no cache this run");
            None
        }
    }
}

#[cfg(test)]
#[path = "cache_tests.rs"]
pub(crate) mod tests;
