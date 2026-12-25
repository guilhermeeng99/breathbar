//! The quit planner (SPEC-0014 §3.4). PURE except `canon`, which resolves
//! symlinks for the `bundle:` GUI match.

use std::collections::HashSet;
#[cfg(target_os = "macos")]
use std::path::{Path, PathBuf};

use crate::processes::ProcUsage;

/// Bound of the ppid walk, as in `processes::group`.
pub const MAX_PPID_HOPS: usize = 32;

/// One process of the row at the moment of acting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub pid: i32,
    pub start_secs: u64,
    pub via_host: bool,
    pub ppid: Option<i32>,
}

impl From<&ProcUsage> for Target {
    fn from(p: &ProcUsage) -> Self {
        Self {
            pid: p.pid,
            start_secs: p.start_secs,
            via_host: p.via_host,
            ppid: p.ppid,
        }
    }
}

/// What the command signals once the main-thread job has called
/// `terminate()` (or its force variant) on the GUI pids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub sigterm: Vec<i32>,
    pub sigkill: Vec<i32>,
    /// GUI pids that get `SIGKILL` after `ESCALATE_AFTER` if still alive.
    pub escalate: Vec<Target>,
    /// The pids that decide "still running" (§3.5); graceful only.
    pub watched: Vec<i32>,
    /// `via_extra` pids left out because the confirmation did not show them.
    pub mismatch: usize,
}

/// `t` reaches a pid of `roots` by its ppid chain, followed through
/// `targets` only, in at most `MAX_PPID_HOPS` hops. `None` ends the chain.
pub fn descends_from(t: &Target, targets: &[Target], roots: &HashSet<i32>) -> bool {
    let mut next = t.ppid;
    for _ in 0..MAX_PPID_HOPS {
        let Some(pid) = next else { return false };
        if roots.contains(&pid) {
            return true;
        }
        match targets.iter().find(|x| x.pid == pid) {
            Some(parent) if parent.pid != t.pid => next = parent.ppid,
            _ => return false,
        }
    }
    false
}

/// The graceful signal list: `via_host` targets that are not GUI pids and do
/// not descend from one, in `targets` order.
pub fn via_extra(targets: &[Target], gui: &HashSet<i32>) -> Vec<i32> {
    targets
        .iter()
        .filter(|t| t.via_host && !gui.contains(&t.pid) && !descends_from(t, targets, gui))
        .map(|t| t.pid)
        .collect()
}

/// The confirmation predicted a GUI set (`main_exe` pids of an app row), so
/// it showed the app copy and only the `via_extra` lines (§3.1 item 3).
/// `no_app`, here and below: an own row, or a row listed as having no app
/// (§3.5 "Rows with no app").
pub fn predicts_gui(no_app: bool, procs: &[ProcUsage]) -> bool {
    !no_app && procs.iter().any(|p| p.main_exe)
}

/// `AppRowDto.quit_extra` (§3.2): `via_extra` with the GUI set predicted by
/// `main_exe`. Empty for rows with no predicted GUI pid, whose confirmation
/// lists every process instead. In `procs` order.
pub fn predicted_extra(no_app: bool, procs: &[ProcUsage]) -> Vec<&ProcUsage> {
    if !predicts_gui(no_app, procs) {
        return Vec::new();
    }
    let gui: HashSet<i32> = procs.iter().filter(|p| p.main_exe).map(|p| p.pid).collect();
    let targets: Vec<Target> = procs.iter().map(Target::from).collect();
    let extra: HashSet<i32> = via_extra(&targets, &gui).into_iter().collect();
    procs.iter().filter(|p| extra.contains(&p.pid)).collect()
}

/// The processes the confirmation tells the user about (§3.1 item 3):
/// `via_extra` next to the app copy, else every process of the row.
pub fn shown(no_app: bool, procs: &[ProcUsage]) -> Vec<&ProcUsage> {
    if predicts_gui(no_app, procs) {
        predicted_extra(no_app, procs)
    } else {
        procs.iter().collect()
    }
}

/// §3.4 table, `force = false`. `shown` is what the confirmation named;
/// `gui_predicted` says it predicted a GUI set (`predicts_gui`).
pub fn graceful(
    targets: &[Target],
    gui: &HashSet<i32>,
    shown: &HashSet<i32>,
    gui_predicted: bool,
) -> Plan {
    if gui.is_empty() && gui_predicted {
        // The confirmation listed only `shown`; AppKit found no GUI pid to
        // `terminate()`. Never signal a pid the user was not shown (§6).
        let sigterm: Vec<i32> = targets
            .iter()
            .map(|t| t.pid)
            .filter(|p| shown.contains(p))
            .collect();
        return Plan {
            mismatch: targets.len() - sigterm.len(),
            watched: sigterm.clone(),
            sigterm,
            ..Plan::default()
        };
    }
    if gui.is_empty() {
        let all: Vec<i32> = targets.iter().map(|t| t.pid).collect();
        return Plan {
            sigterm: all.clone(),
            watched: all,
            ..Plan::default()
        };
    }
    let extra = via_extra(targets, gui);
    let sigterm: Vec<i32> = extra
        .iter()
        .copied()
        .filter(|p| shown.contains(p))
        .collect();
    let mut watched: Vec<i32> = targets
        .iter()
        .map(|t| t.pid)
        .filter(|p| gui.contains(p))
        .collect();
    watched.extend(&sigterm);
    Plan {
        mismatch: extra.len() - sigterm.len(),
        sigterm,
        watched,
        ..Plan::default()
    }
}

/// §3.4 table, `force = true`, over the live force targets (§3.5).
pub fn force(targets: &[Target], gui: &HashSet<i32>) -> Plan {
    let (escalate, rest): (Vec<Target>, Vec<Target>) =
        targets.iter().partition(|t| gui.contains(&t.pid));
    Plan {
        sigkill: rest.iter().map(|t| t.pid).collect(),
        escalate,
        ..Plan::default()
    }
}

/// `canonicalize` (symlinks, cryptexes), then drop a leading
/// `/System/Volumes/Data` (the firmlink form it leaves as is). A path that
/// fails to canonicalise is compared as given.
#[cfg(target_os = "macos")]
pub fn canon(path: &Path) -> PathBuf {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    match real.strip_prefix("/System/Volumes/Data") {
        Ok(rest) => Path::new("/").join(rest),
        Err(_) => real,
    }
}

/// GUI membership of one `NSRunningApplication` (§3.4): its bundle id equals
/// a bundle-id key, or for a `bundle:` key its bundle URL is the row's bundle.
#[cfg(target_os = "macos")]
pub fn gui_match(
    key: &str,
    bundle_path: &Path,
    app_bundle_id: Option<&str>,
    app_bundle_path: Option<&Path>,
) -> bool {
    if key.starts_with("bundle:") {
        return app_bundle_path.is_some_and(|p| canon(p) == canon(bundle_path));
    }
    app_bundle_id.is_some_and(|id| id.to_ascii_lowercase() == key)
}
