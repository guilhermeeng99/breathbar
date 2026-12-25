//! The top-apps sub-DTO (SPEC-0009 §3.1), owned by SPEC-0011 §3.3: the
//! `Unavailable` variant, both display orders, totals and per-process rows.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::health::causes::cpu_bucket;
use crate::processes::{AppUsage, ProcUsage, ProcessSnapshot};
use crate::quit::plan::{self, Target};
use crate::quit::{QuitInputs, QuitPhase, deny};
use crate::sampler::Sample;

/// Rows per order: the union of the memory and CPU top lists (≤ 2 × this).
pub const TOP_PER_ORDER: usize = 20;

/// Processes per row: the union of the top this-many by memory and by CPU.
pub const TOP_PROCESSES: usize = 10;

/// `quit_extra` rows sent (SPEC-0014 §3.1 item 3: up to 5 "name (pid)" lines).
pub const QUIT_EXTRA_SHOWN: usize = 5;

/// `{"status":"pending"}`, `{"status":"unavailable"}` or
/// `{"status":"ready", "rows": […], …}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum AppsDto {
    /// No process snapshot yet ("still measuring").
    Pending,
    /// The process sampler failed to start; no snapshot will come.
    Unavailable,
    Ready(TopAppsDto),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopAppsDto {
    /// Memory order; the display order comes from `memory_order`/`cpu_order`.
    pub rows: Vec<AppRowDto>,
    pub system_bucket_bytes: u64,
    /// Keys of `top_by_memory(TOP_PER_ORDER)`.
    pub memory_order: Vec<String>,
    /// Keys of `top_by_cpu(TOP_PER_ORDER)`.
    pub cpu_order: Vec<String>,
    /// All app rows in the process snapshot.
    pub app_count: u32,
    /// Σ `apps.memory_bytes`.
    pub total_memory_bytes: u64,
    /// `readable_cpu_pct()`.
    pub total_cpu_pct: f32,
    /// SPEC-0007 §3.7's CPU system bucket; `None` without a CPU reading.
    pub system_bucket_cpu_pct: Option<f32>,
    /// `MemorySample.total`, for "38% da memória".
    pub ram_bytes: u64,
    /// Rows that are not in `rows` and have not closed: a quit that is not done.
    /// Always empty on macOS, and then left out (SPEC-0032 §3.9).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quit_running: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRowDto {
    pub key: String,
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_pct: f32,
    /// `AppUsage.bundle_path.is_some()`: `get_app_icons` can render it.
    pub has_icon: bool,
    /// All processes of the app.
    pub process_count: u32,
    /// ≤ 2 × `TOP_PROCESSES`, in `ProcUsage` order.
    pub processes: Vec<ProcessRowDto>,
    /// Not deny-listed and not `Done` (SPEC-0014 §3.2).
    pub can_quit: bool,
    /// `AppUsage.own_row`: a terminal/IDE child row.
    pub own_row: bool,
    /// `plan::predicts_gui`, from the executable paths and AppKit's answer to
    /// the row's last request: quitting asks the app itself, so the
    /// confirmation shows the app copy; false = it lists every process of the
    /// row. A prediction (SPEC-0014 §3.5, §6).
    pub quit_asks_app: bool,
    /// What the confirmation must add (SPEC-0032 §3.9). Never on macOS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quit_note: Option<QuitNoteDto>,
    /// From the quit tracker; `None` when idle.
    pub quit: Option<QuitPhaseDto>,
    /// App rows only: the predicted `via_extra` pids, ≤ `QUIT_EXTRA_SHOWN`.
    pub quit_extra: Vec<ProcessRowDto>,
    pub quit_extra_count: u32,
    /// `plan::shown`, for the quit tracker only: `(pid, start_secs)` of every
    /// process the confirmation names (SPEC-0014 §3.5).
    #[serde(skip)]
    pub quit_shown: Vec<(i32, u64)>,
    /// Every process of the row and whether it has a window, for the requests of
    /// Windows and Linux (SPEC-0032 §3.9). A build for macOS leaves it empty.
    #[serde(skip)]
    pub quit_row: Vec<(Target, bool)>,
}

/// Why quitting may lose what is not saved, in a row that cannot be asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuitNoteDto {
    MayLose,
    EndsNow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuitPhaseDto {
    Quitting,
    StillRunning,
    Forcing,
    Failed,
    Done,
}

impl From<QuitPhase> for QuitPhaseDto {
    fn from(p: QuitPhase) -> Self {
        match p {
            QuitPhase::Quitting => Self::Quitting,
            QuitPhase::StillRunning => Self::StillRunning,
            QuitPhase::Forcing => Self::Forcing,
            QuitPhase::Failed => Self::Failed,
            QuitPhase::Done => Self::Done,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRowDto {
    pub pid: i32,
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_pct: f32,
}

/// Pure. Builds `PanelSnapshot.apps`: `Ready` with a snapshot, else
/// `Unavailable` when the sampler failed, else `Pending`. Quit phases of keys
/// absent from the snapshot are ignored (SPEC-0014 §3.5).
pub fn build(
    sample: &Sample,
    processes: Option<&ProcessSnapshot>,
    processes_unavailable: bool,
    quit: &QuitInputs,
) -> AppsDto {
    let Some(p) = processes else {
        return if processes_unavailable {
            AppsDto::Unavailable
        } else {
            AppsDto::Pending
        };
    };
    let memory_order: Vec<String> = p
        .top_by_memory(TOP_PER_ORDER)
        .iter()
        .map(|a| a.key.clone())
        .collect();
    let cpu_order: Vec<String> = p
        .top_by_cpu(TOP_PER_ORDER)
        .iter()
        .map(|a| a.key.clone())
        .collect();
    let keep: HashSet<&str> = memory_order
        .iter()
        .chain(&cpu_order)
        .map(String::as_str)
        .collect();
    // `p.apps` is in memory order, so every row (CPU-only ones too) is.
    let rows = p
        .apps
        .iter()
        .filter(|a| keep.contains(a.key.as_str()))
        .map(|a| row(a, quit))
        .collect();
    let out_of_sight = quit
        .running
        .iter()
        .filter(|key| !keep.contains(key.as_str()));
    let quit_running = out_of_sight.cloned().collect();
    let total = sample.cpu.total_pct;
    AppsDto::Ready(TopAppsDto {
        rows,
        system_bucket_bytes: p.system_bucket_bytes,
        memory_order,
        cpu_order,
        app_count: u32::try_from(p.apps.len()).unwrap_or(u32::MAX),
        total_memory_bytes: p
            .apps
            .iter()
            .fold(0u64, |sum, a| sum.saturating_add(a.memory_bytes)),
        total_cpu_pct: p.readable_cpu_pct(),
        system_bucket_cpu_pct: total.is_finite().then(|| cpu_bucket(p, total)),
        ram_bytes: sample.memory.total,
        quit_running,
    })
}

fn row(a: &AppUsage, quit: &QuitInputs) -> AppRowDto {
    let phase = quit.phases.get(&a.key).copied();
    let denied = deny::check(&a.key, a.bundle_path.as_deref(), &a.pids, &quit.deny).is_some();
    let no_app = a.own_row || quit.no_app.contains(&a.key);
    let extra = plan::predicted_extra(no_app, &a.processes);
    let quit_asks_app = plan::predicts_gui(no_app, &a.processes);
    AppRowDto {
        key: a.key.clone(),
        name: a.name.clone(),
        memory_bytes: a.memory_bytes,
        cpu_pct: a.cpu_pct,
        has_icon: a.bundle_path.is_some(),
        process_count: u32::try_from(a.processes.len()).unwrap_or(u32::MAX),
        processes: top_processes(&a.processes),
        can_quit: !denied && phase != Some(QuitPhase::Done),
        own_row: a.own_row,
        quit_asks_app,
        quit_note: quit_note(std::env::consts::OS, quit_asks_app),
        quit: phase.map(QuitPhaseDto::from),
        quit_extra: extra
            .iter()
            .take(QUIT_EXTRA_SHOWN)
            .map(|p| process_dto(p))
            .collect(),
        quit_extra_count: u32::try_from(extra.len()).unwrap_or(u32::MAX),
        quit_shown: plan::shown(no_app, &a.processes)
            .iter()
            .map(|p| (p.pid, p.start_secs))
            .collect(),
        quit_row: if cfg!(all(target_os = "macos", not(test))) {
            Vec::new()
        } else {
            let procs = a.processes.iter();
            procs.map(|p| (Target::from(p), p.main_exe)).collect()
        },
    }
}

/// SPEC-0032 §3.9. An app that is asked can still save. Else Windows ends the
/// processes at once, and Linux sends them `SIGTERM`. macOS keeps its own text.
fn quit_note(os: &str, asks_app: bool) -> Option<QuitNoteDto> {
    match os {
        "windows" if !asks_app => Some(QuitNoteDto::EndsNow),
        "linux" if !asks_app => Some(QuitNoteDto::MayLose),
        _ => None,
    }
}

fn process_dto(p: &ProcUsage) -> ProcessRowDto {
    ProcessRowDto {
        pid: p.pid,
        name: p.name.clone(),
        memory_bytes: p.memory_bytes,
        cpu_pct: p.cpu_pct,
    }
}

/// The union of the top `TOP_PROCESSES` by memory (the `ProcUsage` order's
/// head) and by CPU (desc, then memory desc, then pid asc), in `ProcUsage` order.
fn top_processes(all: &[ProcUsage]) -> Vec<ProcessRowDto> {
    let mut by_cpu: Vec<&ProcUsage> = all.iter().collect();
    by_cpu.sort_by(|a, b| {
        b.cpu_pct
            .total_cmp(&a.cpu_pct)
            .then(b.memory_bytes.cmp(&a.memory_bytes))
            .then(a.pid.cmp(&b.pid))
    });
    let keep: HashSet<i32> = all
        .iter()
        .take(TOP_PROCESSES)
        .chain(by_cpu.into_iter().take(TOP_PROCESSES))
        .map(|p| p.pid)
        .collect();
    all.iter()
        .filter(|p| keep.contains(&p.pid))
        .map(process_dto)
        .collect()
}

#[cfg(test)]
#[path = "apps_tests.rs"]
mod tests;
