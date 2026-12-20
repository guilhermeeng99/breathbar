//! PURE grouping (SPEC-0005 §3.4): raw processes → app rows, totals and the
//! sort. Knows nothing about libc or objc2; bundle names come through
//! `BundleLookup` so tests inject a map.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::hosts::is_dev_host;
use super::paths::{file_name, in_xpc_bundle, is_inside, main_bundle, outermost_app};
use super::{AppUsage, ProcUsage};

/// Hops of the parent-chain fallback (§3.4 step 1).
const MAX_PPID_HOPS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Responsible {
    Pid(i32),
    /// The SPI call failed (other users' pids).
    Unknown,
    /// The symbol is missing on this macOS.
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footprint {
    Read(u64),
    /// `EPERM` (root, other users) or another errno.
    Unreadable,
    /// `ESRCH`: exited mid-refresh. Counted in neither total.
    Gone,
}

#[derive(Clone, Debug)]
pub struct RawProc {
    pub pid: i32,
    /// sysinfo `start_time()` (Unix seconds); 0 when not enumerated.
    pub start: u64,
    pub ppid: Option<i32>,
    pub path: Option<PathBuf>,
    pub responsible: Responsible,
    pub footprint: Footprint,
    /// 100 = one core; 0 if no CPU time was used (§3.3 step 5).
    pub cpu_raw: f32,
    /// sysinfo `name()`, only for the `name:` key.
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleMeta {
    pub id: Option<String>,
    pub name: String,
}

pub trait BundleLookup {
    fn meta(&mut self, bundle: &Path) -> BundleMeta;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroupTotals {
    pub readable_bytes: u64,
    pub system_bucket_bytes: u64,
    pub readable_count: usize,
    pub unreadable_count: usize,
}

/// Where one process goes: its row's identity.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    key: String,
    name: String,
    bundle_id: Option<String>,
    bundle_path: Option<PathBuf>,
    own_row: bool,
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
    let mut ordered: Vec<&RawProc> = procs.iter().collect();
    ordered.sort_by_key(|p| p.pid);
    let mut totals = GroupTotals::default();
    let mut rows: HashMap<String, (AppUsage, f32)> = HashMap::new();
    for p in ordered {
        let bytes = match p.footprint {
            Footprint::Read(bytes) => bytes,
            Footprint::Unreadable => {
                totals.unreadable_count += 1;
                continue;
            }
            Footprint::Gone => continue,
        };
        totals.readable_count += 1;
        totals.readable_bytes = totals.readable_bytes.saturating_add(bytes);
        let (row, via_host) = ctx.classify(p, 0);
        let (usage, raw) = rows.entry(row.key.clone()).or_insert_with(|| {
            let usage = AppUsage {
                key: row.key,
                name: row.name,
                bundle_id: row.bundle_id,
                bundle_path: row.bundle_path,
                pids: Vec::new(),
                memory_bytes: 0,
                cpu_pct: 0.0,
                own_row: row.own_row,
                processes: Vec::new(),
            };
            (usage, 0.0)
        });
        usage.pids.push(p.pid);
        usage.memory_bytes = usage.memory_bytes.saturating_add(bytes);
        *raw += p.cpu_raw.max(0.0);
        let main_exe = is_main_exe(usage.bundle_path.as_deref(), p.path.as_deref());
        usage.processes.push(ProcUsage {
            pid: p.pid,
            name: p.path.as_deref().map_or_else(|| p.name.clone(), file_name),
            memory_bytes: bytes,
            cpu_pct: p.cpu_raw.max(0.0),
            start_secs: p.start,
            via_host,
            ppid: p.ppid,
            main_exe,
        });
    }
    let cpus = logical_cpus.max(1) as f32;
    let mut apps: Vec<AppUsage> = rows
        .into_values()
        .map(|(mut usage, raw)| {
            usage.cpu_pct = (raw / cpus).clamp(0.0, 100.0);
            usage.pids.sort_unstable();
            for proc_ in &mut usage.processes {
                proc_.cpu_pct = (proc_.cpu_pct / cpus).clamp(0.0, 100.0);
            }
            usage.processes.sort_by(proc_order);
            usage
        })
        .collect();
    apps.sort_by(by_memory);
    totals.system_bucket_bytes = used_bytes.saturating_sub(totals.readable_bytes);
    (apps, totals)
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

/// Memory desc, then CPU desc, then key asc: a total order (SPEC-0006 dedupe).
pub fn by_memory(a: &AppUsage, b: &AppUsage) -> std::cmp::Ordering {
    b.memory_bytes
        .cmp(&a.memory_bytes)
        .then(b.cpu_pct.total_cmp(&a.cpu_pct))
        .then_with(|| a.key.cmp(&b.key))
}

/// A row's processes (SPEC-0011 §3.2): memory desc, CPU desc, pid asc.
pub fn proc_order(a: &ProcUsage, b: &ProcUsage) -> std::cmp::Ordering {
    b.memory_bytes
        .cmp(&a.memory_bytes)
        .then(b.cpu_pct.total_cmp(&a.cpu_pct))
        .then(a.pid.cmp(&b.pid))
}

/// CPU desc, then memory desc, then key asc.
pub fn by_cpu(a: &AppUsage, b: &AppUsage) -> std::cmp::Ordering {
    b.cpu_pct
        .total_cmp(&a.cpu_pct)
        .then(b.memory_bytes.cmp(&a.memory_bytes))
        .then_with(|| a.key.cmp(&b.key))
}
