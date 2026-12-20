//! Ignored agent checks: AC-14 (`live_transient`, a real snapshot on this Mac)
//! and AC-18 (`health_cost`, run with `--release`).

use std::time::{Duration, Instant};

use super::*;
use crate::health::causes::{PRESENCE_NAMES, measured_cause};
use crate::processes::ProcessSampler;
use crate::sampler::memory::MemoryReader;

#[test]
#[ignore = "agent check: reads this Mac (cargo test -- --ignored live_transient)"]
fn live_transient() {
    let used = MemoryReader::new()
        .unwrap()
        .read(Instant::now())
        .unwrap()
        .0
        .used;
    let mut sampler = ProcessSampler::new().expect("sampler");
    std::thread::sleep(Duration::from_millis(300));
    let snap = sampler.refresh(used).expect("refresh");
    let measured: Vec<(&str, String)> = snap
        .apps
        .iter()
        .filter_map(|a| measured_cause(&a.key).map(|c| (a.key.as_str(), format!("{c:?}"))))
        .collect();
    println!("measured rows: {measured:#?}");
    println!("present_system: {:?}", snap.present_system);
    println!("logical_cpus: {}", snap.logical_cpus);
    assert!(
        snap.apps.iter().any(|a| {
            a.key.starts_with("exe:")
                && (a.key.ends_with("/mdworker_shared") || a.key.ends_with("/bird"))
        }),
        "mdworker_shared or bird as an exe: row"
    );
    assert!(
        snap.present_system
            .iter()
            .any(|(_, n)| PRESENCE_NAMES.contains(&n.as_str()))
    );
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

#[test]
#[ignore = "agent check: cargo test --release -- --ignored health_cost"]
fn health_cost() {
    let apps: Vec<AppUsage> = (0..300)
        .map(|i| {
            app(
                &format!("com.example.app{i}"),
                "App",
                i,
                (i as u64 + 1) * 10_000_000,
                0.3,
            )
        })
        .collect();
    let mut s = Stream::new();
    s.apps = Some(apps);
    // Memory pressure and busy CPU so reasons and culprits are built each step.
    s.sample.memory.pressure = PressureLevel::Warn;
    s.sample.cpu.total_pct = 95.0;
    let (mut plain, mut with_snap) = (Vec::new(), Vec::new());
    for i in 0..10_000u64 {
        let secs = i * 5;
        let snap = i % 6 == 0;
        if snap {
            s.take_snapshot(secs);
        }
        s.sample.at = s.t(secs);
        s.sample.memory.swap_used = i * 1000;
        let started = Instant::now();
        let r = s
            .engine
            .step(&s.sample, s.snap.as_ref(), None, s.t(secs), WALL0 + secs);
        let took = started.elapsed();
        std::hint::black_box(r);
        if snap { &mut with_snap } else { &mut plain }.push(took);
    }
    let (p, w) = (median(plain), median(with_snap));
    println!("health_cost: median without snapshot {p:?}, with snapshot {w:?}");
    assert!(p <= Duration::from_micros(50), "{p:?}");
    assert!(w <= Duration::from_micros(300), "{w:?}");
}
