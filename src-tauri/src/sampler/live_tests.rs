//! AC-2 smoke tests against the live system (ranges only: CI runs on VMs), the
//! `#[ignore]` sample printer for `scripts/check-sampler.sh` and the `#[ignore]`
//! responsible-pid printer for `scripts/measure-idle.sh`.

use std::time::{Duration, Instant};

use super::cpu::CpuReader;
use super::memory::MemoryReader;
use super::sysctl;
use super::{disk, system, worker};

#[test]
fn memory_is_consistent() {
    let mut reader = MemoryReader::new().unwrap();
    let (m, error) = reader.read(Instant::now()).unwrap();
    assert!(error.is_none(), "unknown pressure value: {error:?}");
    assert_eq!(m.total, sysctl::read::<u64>(c"hw.memsize").unwrap());
    assert!(m.used > 0 && m.used <= m.total, "{m:?}");
    assert_eq!(m.app + m.wired + m.compressed, m.used);
    assert!(m.swap_used <= m.swap_total, "{m:?}");
    assert!(m.pressure_pct <= 100);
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
    let real_free = disk::read_real_free().unwrap();
    let (capacity, available) = disk::read_available().unwrap();
    assert!(
        real_free > 0 && real_free <= capacity,
        "{real_free} / {capacity}"
    );
    assert!(
        available > 0 && available <= capacity,
        "{available} / {capacity}"
    );
}

#[test]
fn system_values() {
    let (sys, error) = system::read(None).unwrap();
    assert!(error.is_none(), "{error:?}");
    assert!(sys.uptime_secs > 0);
}

#[test]
fn sampler_thread_runs_at_utility_qos() {
    let qos = std::thread::spawn(|| {
        assert_eq!(worker::set_utility_qos(), 0);
        worker::current_qos()
    })
    .join()
    .unwrap();
    assert_eq!(qos, libc::qos_class_t::QOS_CLASS_UTILITY as u32);
}

/// AC-4: prints one live sample as `BB <key> <value>` lines. CPU covers the
/// 2 s window the script gives `top -l 2 -s 2`.
#[test]
#[ignore = "printer for scripts/check-sampler.sh"]
fn print_sample() {
    let mut cpu = CpuReader::new();
    cpu.rebaseline().unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let cpu_pct = cpu.read().unwrap();
    let (m, _) = MemoryReader::new().unwrap().read(Instant::now()).unwrap();
    let pressure_raw = sysctl::read::<i32>(c"kern.memorystatus_vm_pressure_level").unwrap();
    let (sys, _) = system::read(None).unwrap();
    let real_free = disk::read_real_free().unwrap();
    let (capacity, available) = disk::read_available().unwrap();
    let lines = [
        ("pressure", format!("{:?}", m.pressure)),
        ("pressure_raw", pressure_raw.to_string()),
        ("pressure_pct", m.pressure_pct.to_string()),
        ("total", m.total.to_string()),
        ("app", m.app.to_string()),
        ("wired", m.wired.to_string()),
        ("compressed", m.compressed.to_string()),
        ("swap_used", m.swap_used.to_string()),
        ("swap_total", m.swap_total.to_string()),
        ("cpu", format!("{cpu_pct:.1}")),
        ("real_free", real_free.to_string()),
        ("capacity", capacity.to_string()),
        ("available", available.to_string()),
        ("uptime", sys.uptime_secs.to_string()),
        ("low_power", u8::from(sys.low_power).to_string()),
        ("thermal", format!("{:?}", sys.thermal)),
    ];
    for (key, value) in lines {
        println!("BB {key} {value}");
    }
}

type RespFn = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;

/// AC-7: for each pid in `BREATHBAR_PIDS` (space-separated), prints
/// `BBRESP <pid> <responsible pid>` (−1 when unknown). Fails if the private
/// symbol is missing, so the script stops instead of guessing.
#[test]
#[ignore = "printer for scripts/measure-idle.sh"]
fn print_responsible_pids() {
    // SAFETY: RTLD_DEFAULT search with a NUL-terminated symbol name.
    let sym = unsafe {
        libc::dlsym(
            libc::RTLD_DEFAULT,
            c"responsibility_get_pid_responsible_for_pid".as_ptr(),
        )
    };
    assert!(!sym.is_null(), "responsibility SPI not available");
    // SAFETY: the symbol is libSystem's `pid_t f(pid_t)`, non-null (checked).
    let responsible: RespFn = unsafe { std::mem::transmute::<*mut libc::c_void, RespFn>(sym) };
    let pids = std::env::var("BREATHBAR_PIDS").unwrap_or_default();
    for pid in pids
        .split_whitespace()
        .filter_map(|p| p.parse::<libc::pid_t>().ok())
    {
        // SAFETY: plain C call with an integer argument.
        let r = unsafe { responsible(pid) };
        println!("BBRESP {pid} {}", if r > 0 { r } else { -1 });
    }
}
