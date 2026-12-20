//! The scan cache (SPEC-0018 §3.9): `storage-scan.json` next to the settings,
//! ids and byte counts only (NFR-4). An unreadable file is moved to
//! `storage-scan.bad.json`. The only file in `storage_scan/` that writes.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::catalog::{self, Root};
use super::{CategoryId, CategoryStatus, MeasuredPath, ScanReport};

pub const FILE_NAME: &str = "storage-scan.json";
pub const BAD_FILE_NAME: &str = "storage-scan.bad.json";
const VERSION: u32 = 1;

#[derive(Serialize)]
struct FileOut<'a> {
    version: u32,
    report: &'a ScanReport,
}

#[derive(Deserialize)]
struct FileIn {
    version: u32,
    report: Option<serde_json::Value>,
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

pub fn to_json(report: &ScanReport) -> String {
    serde_json::to_string(&FileOut {
        version: VERSION,
        report,
    })
    .expect("a ScanReport always serialises")
}

/// Unknown ids or statuses, `version` ≠ 1 or bad JSON are errors.
pub fn from_json(text: &str) -> Result<ScanReport, CacheError> {
    let file: FileIn = serde_json::from_str(text).map_err(|e| CacheError::Json(e.to_string()))?;
    if file.version != VERSION {
        return Err(CacheError::Version(file.version));
    }
    let report = file
        .report
        .ok_or_else(|| CacheError::Json("no report".into()))?;
    serde_json::from_value(report).map_err(|e| CacheError::Json(e.to_string()))
}

/// The cached report, or `None` (missing file, I/O error, or a bad file that
/// was moved aside; each logged).
pub fn load(path: &Path) -> Option<ScanReport> {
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

/// Atomic: `<file>.tmp`, `sync_all`, rename over the real file.
pub fn save(path: &Path, report: &ScanReport) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(to_json(report).as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)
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

/// One `read_dir` of `Library/Developer/Xcode` (an `Open` path in `gate`).
fn device_support_dirs(home: &Path) -> Vec<PathBuf> {
    let xcode = home.join(catalog::XCODE_DIR);
    let mut out: Vec<PathBuf> = fs::read_dir(&xcode)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| catalog::is_device_support(e.file_name().as_encoded_bytes()))
        .map(|e| e.path())
        .collect();
    out.sort();
    out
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
