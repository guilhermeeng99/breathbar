//! The top-apps sub-DTO (SPEC-0009 §3.1), owned by SPEC-0011 §3.3: the
//! `Unavailable` variant, both display orders, totals and per-process rows.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::health::causes::cpu_bucket;
use crate::processes::{AppUsage, ProcUsage, ProcessSnapshot};
use crate::sampler::Sample;

/// Rows per order: the union of the memory and CPU top lists (≤ 2 × this).
pub const TOP_PER_ORDER: usize = 20;

/// Processes per row: the union of the top this-many by memory and by CPU.
pub const TOP_PROCESSES: usize = 10;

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
/// `Unavailable` when the sampler failed, else `Pending`.
pub fn build(
    sample: &Sample,
    processes: Option<&ProcessSnapshot>,
    processes_unavailable: bool,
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
        .map(row)
        .collect();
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
    })
}

fn row(a: &AppUsage) -> AppRowDto {
    AppRowDto {
        key: a.key.clone(),
        name: a.name.clone(),
        memory_bytes: a.memory_bytes,
        cpu_pct: a.cpu_pct,
        has_icon: a.bundle_path.is_some(),
        process_count: u32::try_from(a.processes.len()).unwrap_or(u32::MAX),
        processes: top_processes(&a.processes),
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
        .map(|p| ProcessRowDto {
            pid: p.pid,
            name: p.name.clone(),
            memory_bytes: p.memory_bytes,
            cpu_pct: p.cpu_pct,
        })
        .collect()
}

#[cfg(test)]
#[path = "apps_tests.rs"]
mod tests;
