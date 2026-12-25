//! PURE grouping (SPEC-0005 §3.4): raw processes → app rows, totals and the
//! sort. Knows nothing about libc or objc2; bundle names come through
//! `BundleLookup` so tests inject a map.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::AppUsage;
pub use super::aggregate::{Footprint, GroupTotals, RawProc, Responsible};
use super::aggregate::{Row, aggregate};
use super::hosts::is_dev_host;
use super::paths::{file_name, in_xpc_bundle, is_inside, main_bundle, outermost_app};

/// Hops of the parent-chain fallback (§3.4 step 1).
const MAX_PPID_HOPS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleMeta {
    pub id: Option<String>,
    pub name: String,
}

pub trait BundleLookup {
    fn meta(&mut self, bundle: &Path) -> BundleMeta;
}

struct Ctx<'a> {
    by_pid: HashMap<i32, &'a RawProc>,
    bundles: &'a mut dyn BundleLookup,
}

impl Ctx<'_> {
    fn path_of(&self, pid: i32) -> Option<&Path> {
        self.by_pid.get(&pid).and_then(|p| p.path.as_deref())
    }

    /// §3.4 step 1.
    fn host_bundle(&self, p: &RawProc) -> Option<PathBuf> {
        let own = p.path.as_deref().and_then(outermost_app);
        match p.responsible {
            Responsible::Pid(r) => {
                let host = self.path_of(r).and_then(main_bundle);
                if host.is_none() && r != p.pid {
                    own
                } else {
                    host
                }
            }
            Responsible::Unknown | Responsible::Unsupported => own.or_else(|| self.walk(p)),
        }
    }

    /// The parent-chain fallback: the first ancestor with an `outermost_app`.
    fn walk(&self, p: &RawProc) -> Option<PathBuf> {
        ancestors(&self.by_pid, p).find_map(|a| a.path.as_deref().and_then(outermost_app))
    }

    fn app_row(&mut self, bundle: PathBuf) -> Row {
        let meta = self.bundles.meta(&bundle);
        let key = match &meta.id {
            Some(id) => id.to_ascii_lowercase(),
            None => format!("bundle:{}", bundle.display()),
        };
        Row {
            key,
            name: meta.name,
            bundle_id: meta.id,
            bundle_path: Some(bundle),
            own_row: false,
        }
    }

    /// A row for an executable in no `.app`: `exe:` / `name:` key, own or not.
    fn exe_row(p: &RawProc, own: bool) -> Row {
        let (key, name) = match &p.path {
            Some(path) => (format!("exe:{}", path.display()), file_name(path)),
            None => (format!("name:{}", p.name), p.name.clone()),
        };
        Row {
            key: if own { format!("own:{key}") } else { key },
            name,
            bundle_id: None,
            bundle_path: None,
            own_row: own,
        }
    }

    /// §3.4 steps 1–4. `depth` bounds the XPC rule's look at the responsible
    /// process. The flag is SPEC-0014's `via_host`: true exactly on the
    /// terminal/IDE exception's `main_bundle` arm.
    fn classify(&mut self, p: &RawProc, depth: u8) -> (Row, bool) {
        let Some(host) = self.host_bundle(p) else {
            return (Self::exe_row(p, false), false);
        };
        let host_is_dev = self
            .bundles
            .meta(&host)
            .id
            .as_deref()
            .is_some_and(is_dev_host);
        let outside = p.path.as_deref().is_none_or(|exe| !is_inside(&host, exe));
        if !(host_is_dev && outside) {
            return (self.app_row(host), false);
        }
        // Terminal/IDE exception (§3.5).
        if let Some(app) = p.path.as_deref().and_then(main_bundle) {
            return (self.app_row(app), true);
        }
        // XPC services join their responsible process's own row, if it is one.
        if depth == 0
            && p.path.as_deref().is_some_and(in_xpc_bundle)
            && let Responsible::Pid(r) = p.responsible
            && let Some(rp) = self.by_pid.get(&r).copied().filter(|rp| rp.pid != p.pid)
        {
            let (row, _) = self.classify(rp, depth + 1);
            if row.own_row {
                return (row, false);
            }
        }
        (Self::exe_row(p, true), false)
    }
}

/// Groups the readable processes into rows, sorted (§3.4 step 5), and computes
/// the totals (step 6). `procs` may also hold unreadable and gone processes.
pub fn group(
    procs: &[RawProc],
    used_bytes: u64,
    logical_cpus: u32,
    bundles: &mut dyn BundleLookup,
) -> (Vec<AppUsage>, GroupTotals) {
    let mut ctx = Ctx {
        by_pid: procs.iter().map(|p| (p.pid, p)).collect(),
        bundles,
    };
    aggregate(
        procs,
        used_bytes,
        logical_cpus,
        |p| ctx.classify(p, 0),
        |usage, p| is_main_exe(usage.bundle_path.as_deref(), p.path.as_deref()),
    )
}

/// `exe` is `<bundle>/Contents/MacOS/<file>` (SPEC-0014 §3.2 `main_exe`).
pub fn is_main_exe(bundle: Option<&Path>, exe: Option<&Path>) -> bool {
    let (Some(bundle), Some(exe)) = (bundle, exe) else {
        return false;
    };
    exe.parent() == Some(bundle.join("Contents").join("MacOS").as_path())
}

/// The parent chain of `p`, nearest first: at most `MAX_PPID_HOPS` ancestors,
/// stopping at launchd (pid 1), an unknown pid or the first repeated pid.
pub fn ancestors<'a>(
    by_pid: &HashMap<i32, &'a RawProc>,
    p: &RawProc,
) -> impl Iterator<Item = &'a RawProc> {
    let mut seen = HashSet::from([p.pid]);
    let mut next = p.ppid;
    std::iter::from_fn(move || {
        let pid = next.filter(|&pid| pid > 1 && seen.insert(pid))?;
        let ancestor = *by_pid.get(&pid)?;
        next = ancestor.ppid;
        Some(ancestor)
    })
    .take(MAX_PPID_HOPS)
}
