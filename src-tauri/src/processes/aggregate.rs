//! PURE sums (SPEC-0005 §3.4 steps 5 and 6): processes that already know their
//! row → sorted rows and totals. How a process finds its row is `group`'s work.

use std::collections::HashMap;
use std::path::PathBuf;

use super::paths::file_name;
use super::{AppUsage, ProcUsage};

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // a macOS idea; `Unsupported` elsewhere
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
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))] // the other samplers leave it out
    Gone,
}

#[derive(Clone, Debug)]
pub struct RawProc {
    pub pid: i32,
    /// sysinfo `start_time()` (Unix seconds); 0 when not enumerated.
    pub start: u64,
    pub ppid: Option<i32>,
    pub path: Option<PathBuf>,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub responsible: Responsible,
    pub footprint: Footprint,
    /// 100 = one core; 0 if no CPU time was used (§3.3 step 5).
    pub cpu_raw: f32,
    /// sysinfo `name()`, only for the `name:` key.
    pub name: String,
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
pub struct Row {
    pub key: String,
    pub name: String,
    pub bundle_id: Option<String>,
    pub bundle_path: Option<PathBuf>,
    pub own_row: bool,
}

/// Puts each readable process in the row that `classify` names, sorts the rows
/// and computes the totals. `classify` also returns SPEC-0014's `via_host`;
/// `is_main` says whether the process is its row's app copy (`main_exe`).
pub fn aggregate(
    procs: &[RawProc],
    used_bytes: u64,
    logical_cpus: u32,
    mut classify: impl FnMut(&RawProc) -> (Row, bool),
    is_main: impl Fn(&AppUsage, &RawProc) -> bool,
) -> (Vec<AppUsage>, GroupTotals) {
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
        let (row, via_host) = classify(p);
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
        let main_exe = is_main(usage, p);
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
