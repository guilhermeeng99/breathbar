//! PURE culprits, the system bucket and the transient-cause dictionary
//! (SPEC-0007 §3.7).

use std::cmp::Ordering;
use std::collections::HashSet;

use super::thresholds::{CPU_CULPRITS, MEMORY_CULPRITS};
use crate::processes::{AppUsage, ProcessSnapshot};

#[cfg(target_os = "linux")]
pub use super::causes_linux::{DICTIONARY, PRESENCE_NAMES, PRESENCE_ORDER};
#[cfg(target_os = "windows")]
pub use super::causes_windows::{DICTIONARY, PRESENCE_NAMES, PRESENCE_ORDER};

/// Ordered so that apps sort before System on a full tie.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CulpritKey {
    /// `AppUsage.key`.
    App(String),
    System,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Culprit {
    pub key: CulpritKey,
    /// `""` for System: the tray and panel translate `app.system`.
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_pct: f32,
    pub cause: Option<Cause>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cause {
    pub id: CauseId,
    pub certainty: Certainty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Each system makes only its own part.
pub enum CauseId {
    Spotlight,
    Photos,
    ICloud,
    TimeMachine,
    MacosUpdate,
    // Windows and Linux (SPEC-0031 §3.9); macOS never makes one of these.
    SearchIndex,
    Antivirus,
    SystemUpdate,
    Maintenance,
    CloudSync,
    Backup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certainty {
    Measured,
    Probable,
}

/// One row of the dictionary: executable file names readable as the user
/// (measured), and root/system process names (presence only).
pub struct Entry {
    pub id: CauseId,
    pub measured: &'static [&'static str],
    pub presence: &'static [&'static str],
}

#[cfg(target_os = "macos")]
pub const DICTIONARY: &[Entry] = &[
    Entry {
        id: CauseId::Spotlight,
        measured: &["mdworker_shared"],
        presence: &["mds", "mds_stores"],
    },
    Entry {
        id: CauseId::Photos,
        measured: &["photoanalysisd", "mediaanalysisd"],
        presence: &[],
    },
    Entry {
        id: CauseId::ICloud,
        measured: &["bird", "cloudd", "fileproviderd"],
        presence: &["cloudd"],
    },
    Entry {
        id: CauseId::TimeMachine,
        measured: &[],
        presence: &["backupd"],
    },
    Entry {
        id: CauseId::MacosUpdate,
        measured: &[],
        presence: &["softwareupdated"],
    },
];

/// The unreadable process names `ProcessSnapshot.present_system` keeps.
#[cfg(target_os = "macos")]
pub const PRESENCE_NAMES: &[&str] = &["mds", "mds_stores", "cloudd", "backupd", "softwareupdated"];

/// D1 rule 3: the order when several presence causes qualify.
#[cfg(target_os = "macos")]
const PRESENCE_ORDER: [CauseId; 4] = [
    CauseId::Spotlight,
    CauseId::TimeMachine,
    CauseId::MacosUpdate,
    CauseId::ICloud,
];

/// The executable file name behind an `exe:`, `name:`, `own:exe:` or
/// `own:name:` key; `None` for bundle rows.
fn exe_name(key: &str) -> Option<&str> {
    let key = key.strip_prefix("own:").unwrap_or(key);
    if let Some(path) = key.strip_prefix("exe:") {
        return path.rsplit(std::path::MAIN_SEPARATOR).next();
    }
    key.strip_prefix("name:")
}

/// A measurable match on a culprit row's key.
pub fn measured_cause(key: &str) -> Option<CauseId> {
    let name = exe_name(key)?;
    DICTIONARY
        .iter()
        .find(|e| e.measured.contains(&name))
        .map(|e| e.id)
}

/// D1: a `present_system` entry whose pid was not in the first snapshot.
pub fn presence_cause(present: &[(i32, String)], baseline: &HashSet<i32>) -> Option<CauseId> {
    let fresh: Vec<&str> = present
        .iter()
        .filter(|(pid, _)| !baseline.contains(pid))
        .map(|(_, name)| name.as_str())
        .collect();
    PRESENCE_ORDER.into_iter().find(|id| {
        DICTIONARY
            .iter()
            .filter(|e| e.id == *id)
            .any(|e| e.presence.iter().any(|n| fresh.contains(n)))
    })
}

pub fn app_culprit(app: &AppUsage) -> Culprit {
    Culprit {
        key: CulpritKey::App(app.key.clone()),
        name: app.name.clone(),
        memory_bytes: app.memory_bytes,
        cpu_pct: app.cpu_pct,
        cause: measured_cause(&app.key).map(|id| Cause {
            id,
            certainty: Certainty::Measured,
        }),
    }
}

fn system_culprit(snap: &ProcessSnapshot, cpu_bucket: f32) -> Culprit {
    Culprit {
        key: CulpritKey::System,
        name: String::new(),
        memory_bytes: snap.system_bucket_bytes,
        cpu_pct: cpu_bucket,
        cause: None,
    }
}

/// The CPU system bucket: `max(0, total − Σ readable)`; approximate (§3.7).
pub fn cpu_bucket(snap: &ProcessSnapshot, total_pct: f32) -> f32 {
    (total_pct - snap.readable_cpu_pct()).max(0.0)
}

/// Top `n` of the apps plus System by `metric` desc; ties go to the lower key,
/// System after apps. The System culprit gets its presence cause here.
fn top(
    snap: &ProcessSnapshot,
    total_pct: f32,
    baseline: Option<&HashSet<i32>>,
    n: usize,
    metric: impl Fn(u64, f32) -> f64,
) -> Vec<Culprit> {
    let bucket = cpu_bucket(snap, total_pct);
    // Candidates by reference (`None` = System); only the winners are cloned.
    let value = |c: Option<&AppUsage>| match c {
        Some(a) => metric(a.memory_bytes, a.cpu_pct),
        None => metric(snap.system_bucket_bytes, bucket),
    };
    let order = |a: &Option<&AppUsage>, b: &Option<&AppUsage>| {
        value(*b)
            .partial_cmp(&value(*a))
            .unwrap_or(Ordering::Equal)
            .then_with(|| match (a, b) {
                (Some(x), Some(y)) => x.key.cmp(&y.key),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            })
    };
    // One pass keeping the best `n` (n ≤ 2): no sort of ~300 rows per step.
    let mut all: Vec<Option<&AppUsage>> = Vec::with_capacity(n + 1);
    for c in snap.apps.iter().map(Some).chain(std::iter::once(None)) {
        if all.len() == n
            && all
                .last()
                .is_some_and(|last| order(&c, last) != Ordering::Less)
        {
            continue;
        }
        let at = all.partition_point(|x| order(x, &c) == Ordering::Less);
        all.insert(at, c);
        all.truncate(n);
    }
    let mut all: Vec<Culprit> = all
        .into_iter()
        .map(|c| c.map_or_else(|| system_culprit(snap, bucket), app_culprit))
        .collect();
    if let Some(baseline) = baseline {
        for c in all.iter_mut().filter(|c| c.key == CulpritKey::System) {
            c.cause = presence_cause(&snap.present_system, baseline).map(|id| Cause {
                id,
                certainty: Certainty::Probable,
            });
        }
    }
    all
}

/// Memory reasons (R1–R4): the top `MEMORY_CULPRITS` by bytes.
pub fn memory_culprits(
    snap: &ProcessSnapshot,
    total_pct: f32,
    baseline: Option<&HashSet<i32>>,
) -> Vec<Culprit> {
    top(snap, total_pct, baseline, MEMORY_CULPRITS, |bytes, _| {
        bytes as f64
    })
}

/// CPU busy (R5): the top `CPU_CULPRITS` by CPU, System = the CPU bucket.
pub fn cpu_culprits(
    snap: &ProcessSnapshot,
    total_pct: f32,
    baseline: Option<&HashSet<i32>>,
) -> Vec<Culprit> {
    top(snap, total_pct, baseline, CPU_CULPRITS, |_, cpu| {
        f64::from(cpu)
    })
}
