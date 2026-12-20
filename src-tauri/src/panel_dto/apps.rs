//! The top-apps sub-DTO (SPEC-0009 §3.1). Owned by SPEC-0011, which adds
//! fields, the `Unavailable` variant and the order arrays.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::processes::ProcessSnapshot;

/// Rows per order: the union of the memory and CPU top lists (≤ 2 × this).
pub const TOP_PER_ORDER: usize = 20;

/// `{"status":"pending"}` or `{"status":"ready", "rows": […], …}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum AppsDto {
    /// No process snapshot yet ("still measuring").
    Pending,
    Ready(TopAppsDto),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopAppsDto {
    /// Memory order; no display order (SPEC-0011 adds `memoryOrder`/`cpuOrder`).
    pub rows: Vec<AppRowDto>,
    pub system_bucket_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRowDto {
    pub key: String,
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_pct: f32,
}

/// Rows = the deduplicated union of `top_by_memory(TOP_PER_ORDER)` and
/// `top_by_cpu(TOP_PER_ORDER)`, all in memory order (SPEC-0005's apps sort).
pub fn build(processes: Option<&ProcessSnapshot>) -> AppsDto {
    let Some(p) = processes else {
        return AppsDto::Pending;
    };
    let mut keep: HashSet<&str> = p
        .top_by_memory(TOP_PER_ORDER)
        .iter()
        .map(|a| a.key.as_str())
        .collect();
    keep.extend(p.top_by_cpu(TOP_PER_ORDER).iter().map(|a| a.key.as_str()));
    let rows = p
        .apps
        .iter()
        .filter(|a| keep.contains(a.key.as_str()))
        .map(|a| AppRowDto {
            key: a.key.clone(),
            name: a.name.clone(),
            memory_bytes: a.memory_bytes,
            cpu_pct: a.cpu_pct,
        })
        .collect();
    AppsDto::Ready(TopAppsDto {
        rows,
        system_bucket_bytes: p.system_bucket_bytes,
    })
}
