//! SPEC-0031 AC-8: the real collectors of Windows and Linux, ranges only. They run
//! with every `cargo test`; `live_ci` compares with a second source.

use std::time::{Duration, Instant};

use super::cpu::CpuReader;
use super::memory::MemoryReader;
use super::{ThermalState, system, volume, worker};

#[test]
fn memory_is_consistent() {
    let mut reader = MemoryReader::new().unwrap();
    let (first, error) = reader.read(Instant::now()).unwrap();
    assert_eq!(error, None);
    assert!(first.total > 0 && first.used > 0, "{first:?}");
    assert!(first.used <= first.total, "{first:?}");
    assert!(first.swap_used <= first.swap_total, "{first:?}");
    assert!(first.pressure_pct <= 100, "{first:?}");
    assert_eq!(first.swapouts_total, 0, "a first read is no growth");
    assert_eq!(first.swapouts_per_sec, 0.0);
    std::thread::sleep(Duration::from_millis(50));
    let (second, _) = reader.read(Instant::now()).unwrap();
    assert_eq!(second.total, first.total);
    assert!(second.swapouts_per_sec >= 0.0, "{second:?}");
}

#[test]
fn cpu_is_a_percentage_after_a_baseline() {
    let mut cpu = CpuReader::new();
    cpu.rebaseline().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let pct = cpu.read().unwrap();
    assert!((0.0..=100.0).contains(&pct), "{pct}");
}

#[test]
fn disk_values_are_within_capacity() {
    let (capacity, available) = volume::read().unwrap();
    assert!(
        available > 0 && available <= capacity,
        "{available} / {capacity}"
    );
}

#[test]
fn system_values() {
    let (sys, error) = system::read(None).unwrap();
    assert_eq!(error, None);
    assert_eq!(sys.thermal, ThermalState::Nominal);
    assert!(sys.uptime_secs > 0);
    let asleep = system::time_asleep().expect("both clocks answer");
    assert!(asleep.as_secs() <= sys.uptime_secs, "{asleep:?}");
}

#[test]
fn the_sampler_can_lower_its_priority() {
    // In a thread of its own: the others keep theirs.
    let rc = std::thread::spawn(worker::set_utility_qos).join().unwrap();
    assert_eq!(rc, 0);
}
