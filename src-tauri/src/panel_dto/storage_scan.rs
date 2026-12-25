//! The scan part of the storage sub-DTO (SPEC-0020 §3.2): what takes the most
//! space, by category, from SPEC-0018's last good report. PURE. No path, file
//! or project name crosses IPC; Full Disk Access and the blocked places are
//! `StorageDto.access` (SPEC-0019), not here.

use serde::{Deserialize, Serialize};

use crate::privacy::{self, AccessContext, Gate};
use crate::storage_scan::{CategoryId, CategoryResult, CategoryStatus, ScanReport, ScanState};

/// Rows below this many bytes (1 MB, decimal like `formatDisk`) are not
/// listed; they only add to `hidden_count`.
pub const MIN_ROW_BYTES: u64 = 1_000_000;

/// The category ids the panel knows. The order is the tie-break order of the
/// list (§3.2); `LocalSnapshots` is the count-only Time Machine row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CategoryIdDto {
    Trash,
    Downloads,
    AppCaches,
    DeviceBackups,
    Docker,
    Xcode,
    NodeModules,
    PackageCaches,
    MailMessages,
    LocalSnapshots,
    // Only Windows and Linux have the last four (SPEC-0034 §3.5).
    SystemUpdates,
    Wsl,
    SandboxedApps,
    SystemLogs,
}

impl From<CategoryId> for CategoryIdDto {
    fn from(id: CategoryId) -> Self {
        match id {
            CategoryId::Trash => Self::Trash,
            CategoryId::Downloads => Self::Downloads,
            CategoryId::AppCaches => Self::AppCaches,
            CategoryId::Xcode => Self::Xcode,
            CategoryId::PackageCaches => Self::PackageCaches,
            CategoryId::Docker => Self::Docker,
            CategoryId::DeviceBackups => Self::DeviceBackups,
            CategoryId::MailMessages => Self::MailMessages,
            CategoryId::NodeModules => Self::NodeModules,
            CategoryId::SystemUpdates => Self::SystemUpdates,
            CategoryId::Wsl => Self::Wsl,
            CategoryId::SandboxedApps => Self::SandboxedApps,
            CategoryId::SystemLogs => Self::SystemLogs,
        }
    }
}

impl CategoryIdDto {
    /// The scanner's category, `None` for the count-only `LocalSnapshots`.
    pub fn scan_id(self) -> Option<CategoryId> {
        Some(match self {
            Self::Trash => CategoryId::Trash,
            Self::Downloads => CategoryId::Downloads,
            Self::AppCaches => CategoryId::AppCaches,
            Self::DeviceBackups => CategoryId::DeviceBackups,
            Self::Docker => CategoryId::Docker,
            Self::Xcode => CategoryId::Xcode,
            Self::NodeModules => CategoryId::NodeModules,
            Self::PackageCaches => CategoryId::PackageCaches,
            Self::MailMessages => CategoryId::MailMessages,
            Self::LocalSnapshots => return None,
            Self::SystemUpdates => CategoryId::SystemUpdates,
            Self::Wsl => CategoryId::Wsl,
            Self::SandboxedApps => CategoryId::SandboxedApps,
            Self::SystemLogs => CategoryId::SystemLogs,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageScanDto {
    /// A scan is in progress now.
    pub running: bool,
    /// End of the last scan, ok or failed.
    pub last_attempt_unix: Option<u64>,
    /// The last attempt produced no result.
    pub failed: bool,
    /// The last good result, kept while running or after a failure.
    pub result: Option<ScanResultDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResultDto {
    /// `ScanReport.scanned_at_unix`.
    pub finished_at_unix: u64,
    /// Already filtered and sorted.
    pub categories: Vec<CategoryDto>,
    /// Measured but under 1 MB, not listed.
    pub hidden_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryDto {
    pub id: CategoryIdDto,
    /// `None` only for count-only categories.
    pub bytes: Option<u64>,
    /// `localSnapshots`: the number of snapshots.
    pub count: Option<u32>,
    /// `false`: status `Partial`, or `unreadable_dirs > 0`.
    pub complete: bool,
    /// At least one path `privacy::gate` allows now (§3.4).
    pub revealable: bool,
}

/// What the scan part is built from (SPEC-0020 §3.2): SPEC-0018's state and
/// the current `AccessContext` (`None` until the scanner knows its home).
#[derive(Clone, Copy, Debug)]
pub struct ScanInput<'a> {
    pub scan: &'a ScanState,
    pub ctx: Option<&'a AccessContext>,
}

fn measured(c: &CategoryResult) -> bool {
    matches!(c.status, CategoryStatus::Measured | CategoryStatus::Partial)
}

/// The same gate `reveal_in_finder` applies first: a button is shown only
/// when at least one measured path may be touched now.
fn revealable(c: &CategoryResult, ctx: Option<&AccessContext>) -> bool {
    ctx.is_some_and(|ctx| {
        c.paths
            .iter()
            .any(|p| privacy::gate(&p.path, ctx) == Gate::Open)
    })
}

/// Rows (sorted) and the number of measured categories under 1 MB.
fn rows(report: &ScanReport, ctx: Option<&AccessContext>) -> (Vec<CategoryDto>, u32) {
    let mut hidden = 0u32;
    let mut rows: Vec<CategoryDto> = Vec::new();
    for c in report.categories.iter().filter(|c| measured(c)) {
        if c.bytes < MIN_ROW_BYTES {
            hidden = hidden.saturating_add(1);
            continue;
        }
        rows.push(CategoryDto {
            id: c.id.into(),
            bytes: Some(c.bytes),
            count: None,
            complete: c.status == CategoryStatus::Measured && c.unreadable_dirs == 0,
            revealable: revealable(c, ctx),
        });
    }
    rows.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.id.cmp(&b.id)));
    if let Some(n) = report.local_snapshots.filter(|n| *n >= 1) {
        rows.push(CategoryDto {
            id: CategoryIdDto::LocalSnapshots,
            bytes: None,
            count: Some(n),
            complete: true,
            revealable: false,
        });
    }
    (rows, hidden)
}

impl StorageScanDto {
    /// Pure (§3.2 builder rules).
    pub fn build(input: ScanInput<'_>) -> Self {
        let s = input.scan;
        Self {
            running: s.running,
            last_attempt_unix: s.last_attempt_unix,
            failed: s.last_failed,
            result: s.report.as_deref().map(|report| {
                let (categories, hidden_count) = rows(report, input.ctx);
                ScanResultDto {
                    finished_at_unix: report.scanned_at_unix,
                    categories,
                    hidden_count,
                }
            }),
        }
    }
}

#[cfg(test)]
#[path = "storage_scan_tests.rs"]
pub(crate) mod tests;
