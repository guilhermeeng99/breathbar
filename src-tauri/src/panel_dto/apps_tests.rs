//! SPEC-0011 AC-2, AC-3, AC-4: `panel_dto::apps` over synthetic inputs.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value, json};

use super::*;
use crate::health::causes::cpu_bucket;
use crate::health::tests::{app, ok_sample, snapshot};
use crate::processes::{AppUsage, ProcUsage, ProcessSnapshot};

const MB: u64 = 1 << 20;

fn ready(dto: AppsDto) -> TopAppsDto {
    match dto {
        AppsDto::Ready(a) => a,
        other => panic!("not ready: {other:?}"),
    }
}

/// 40 apps in memory order; app 29 is the busiest CPU user; odd apps have a bundle.
fn forty() -> ProcessSnapshot {
    let apps = (0..40u64)
        .map(|i| {
            let cpu = match i {
                29 => 80.0,
                0..10 => 1.0 + i as f32,
                _ => 0.0,
            };
            let mut a = app(
                &format!("com.test.app{i:02}"),
                &format!("App {i}"),
                i as i32 + 100,
                (100 - i) * MB,
                cpu,
            );
            if i % 2 == 1 {
                a.bundle_path = Some(PathBuf::from(format!("/Applications/App {i}.app")));
            }
            a
        })
        .collect();
    let mut p = snapshot(Instant::now(), apps);
    p.system_bucket_bytes = 3 * MB;
    p
}

#[test]
fn pending_and_unavailable() {
    let s = ok_sample();
    let json = |dto| serde_json::to_value(dto).unwrap();
    assert_eq!(json(build(&s, None, false)), json!({"status": "pending"}));
    assert_eq!(
        json(build(&s, None, true)),
        json!({"status": "unavailable"})
    );
    // A snapshot wins over the flag.
    assert!(matches!(build(&s, Some(&forty()), true), AppsDto::Ready(_)));
}

/// AC-2.
#[test]
fn orders_rows_and_totals() {
    let s = ok_sample();
    let p = forty();
    let a = ready(build(&s, Some(&p), false));
    let mem: Vec<&str> = p.top_by_memory(20).iter().map(|a| a.key.as_str()).collect();
    let cpu: Vec<&str> = p.top_by_cpu(20).iter().map(|a| a.key.as_str()).collect();
    assert_eq!(a.memory_order, mem);
    assert_eq!(a.cpu_order, cpu);
    assert_eq!(a.cpu_order[0], "com.test.app29");

    let keys: Vec<&str> = a.rows.iter().map(|r| r.key.as_str()).collect();
    let unique: HashSet<&str> = keys.iter().copied().collect();
    assert_eq!(unique.len(), keys.len(), "no duplicates");
    assert!(keys.len() <= 2 * TOP_PER_ORDER);
    let want: HashSet<&str> = mem.iter().chain(&cpu).copied().collect();
    assert_eq!(unique, want);
    assert!(keys.contains(&"com.test.app29"), "CPU-heavy 30th by memory");
    let memory: Vec<u64> = a.rows.iter().map(|r| r.memory_bytes).collect();
    assert!(memory.windows(2).all(|w| w[0] >= w[1]), "memory order");

    assert_eq!(a.app_count, 40);
    assert_eq!(a.total_memory_bytes, (61..=100).sum::<u64>() * MB);
    assert!((a.total_cpu_pct - p.readable_cpu_pct()).abs() < 1e-4);
    assert_eq!(a.system_bucket_bytes, 3 * MB);
    assert_eq!(a.ram_bytes, s.memory.total);
    assert_eq!(
        a.system_bucket_cpu_pct,
        Some(cpu_bucket(&p, s.cpu.total_pct))
    );
    for r in &a.rows {
        let i: u64 = r.key["com.test.app".len()..].parse().unwrap();
        assert_eq!(r.has_icon, i % 2 == 1, "{}", r.key);
        assert_eq!(r.process_count, 1);
    }
}

#[test]
fn cpu_system_bucket_is_never_negative_and_none_without_a_reading() {
    let mut s = ok_sample();
    let p = forty();
    s.cpu.total_pct = 1.0; // below the readable sum
    assert_eq!(
        ready(build(&s, Some(&p), false)).system_bucket_cpu_pct,
        Some(0.0)
    );
    s.cpu.total_pct = f32::NAN;
    assert_eq!(
        ready(build(&s, Some(&p), false)).system_bucket_cpu_pct,
        None
    );
}

fn proc_rows(n: i32, name: impl Fn(i32) -> String) -> Vec<ProcUsage> {
    let mut rows: Vec<ProcUsage> = (0..n)
        .map(|i| ProcUsage {
            pid: 1000 + i,
            name: name(i),
            // Memory falls with i; CPU only on the last ten (smallest) processes.
            memory_bytes: (n - i) as u64 * MB,
            cpu_pct: if i >= n - 10 {
                1.0 + (i % 10) as f32
            } else {
                0.0
            },
        })
        .collect();
    rows.sort_by(|a, b| {
        b.memory_bytes
            .cmp(&a.memory_bytes)
            .then(b.cpu_pct.total_cmp(&a.cpu_pct))
            .then(a.pid.cmp(&b.pid))
    });
    rows
}

fn big_app(key: &str, n: i32, name: impl Fn(i32) -> String) -> AppUsage {
    let processes = proc_rows(n, name);
    let mut a = app(key, key, 1000, 0, 0.0);
    a.pids = processes.iter().map(|p| p.pid).collect();
    a.pids.sort_unstable();
    a.memory_bytes = processes.iter().map(|p| p.memory_bytes).sum();
    a.cpu_pct = processes.iter().map(|p| p.cpu_pct).sum();
    a.processes = processes;
    a
}

/// AC-3.
#[test]
fn a_row_sends_the_top_ten_by_memory_and_by_cpu() {
    let p = snapshot(
        Instant::now(),
        vec![big_app("com.test.big", 120, |i| format!("Helper {i}"))],
    );
    let a = ready(build(&ok_sample(), Some(&p), false));
    let row = &a.rows[0];
    assert_eq!(row.process_count, 120);
    assert_eq!(row.processes.len(), 20);
    let pids: HashSet<i32> = row.processes.iter().map(|p| p.pid).collect();
    for i in (0..10).chain(110..120) {
        assert!(pids.contains(&(1000 + i)), "pid {}", 1000 + i);
    }
    let order: Vec<u64> = row.processes.iter().map(|p| p.memory_bytes).collect();
    assert!(order.windows(2).all(|w| w[0] >= w[1]), "ProcUsage order");
}

/// AC-4: camelCase names, and the payload bound.
#[test]
fn camel_case_and_payload_bound() {
    let a = build(&ok_sample(), Some(&forty()), false);
    let v = serde_json::to_value(&a).unwrap();
    for key in [
        "status",
        "rows",
        "systemBucketBytes",
        "memoryOrder",
        "cpuOrder",
        "appCount",
        "totalMemoryBytes",
        "totalCpuPct",
        "systemBucketCpuPct",
        "ramBytes",
    ] {
        assert!(v.get(key).is_some(), "{key}");
    }
    let row = &v["rows"][0];
    for key in [
        "key",
        "name",
        "memoryBytes",
        "cpuPct",
        "hasIcon",
        "processCount",
    ] {
        assert!(row.get(key).is_some(), "rows[].{key}");
    }
    let proc_ = &row["processes"][0];
    for key in ["pid", "name", "memoryBytes", "cpuPct"] {
        assert!(proc_.get(key).is_some(), "processes[].{key}");
    }

    // Worst case (§3.3): the top 20 by memory and by CPU are disjoint, so 40
    // rows, each sending 20 processes. Memory falls with i, CPU rises with i.
    let apps = (0..400)
        .map(|i| {
            let mut a = big_app(&format!("com.example.application{i:03}"), 60, |j| {
                format!("Application {i:03} Helper (Renderer) {j}")
            });
            a.memory_bytes += (400 - i) as u64 * MB;
            a.cpu_pct += i as f32;
            a
        })
        .collect();
    let p = snapshot(Instant::now(), apps);
    let text = serde_json::to_string(&build(&ok_sample(), Some(&p), false)).unwrap();
    let back: Value = serde_json::from_str(&text).unwrap();
    let rows = back["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 40, "disjoint top 20s");
    assert!(
        rows.iter()
            .all(|r| r["processes"].as_array().unwrap().len() == 20)
    );
    assert!(text.len() < 96 * 1024, "{} bytes", text.len());
}
