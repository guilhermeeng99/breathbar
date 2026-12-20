//! Tests that read this Mac: the AC-5 smoke test (CI) and the ignored agent
//! checks AC-9 (`dump_snapshot`), AC-10 (`busy_child_cpu`) and AC-11
//! (`process_refresh_cost`). Run the ignored ones with `--release -- --ignored`.

use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::{ProcessSampler, ProcessSnapshot};
use crate::sampler::memory::MemoryReader;

fn used_bytes() -> u64 {
    let mut reader = MemoryReader::new().expect("memory reader");
    reader.read(Instant::now()).expect("memory sample").0.used
}

fn refresh_after(sampler: &mut ProcessSampler, wait: Duration, used: u64) -> ProcessSnapshot {
    sleep(wait);
    sampler
        .refresh(used)
        .expect("refresh past the 200 ms guard")
}

/// AC-5.
#[test]
fn sampler_smoke() {
    let used = used_bytes();
    let mut sampler = ProcessSampler::new().expect("sampler");
    assert!(
        sampler.refresh(used).is_none(),
        "the guard refuses a refresh right after priming"
    );
    let snap = refresh_after(&mut sampler, Duration::from_millis(250), used);
    assert!(snap.readable_count > 0);
    assert!(snap.unreadable_count > 0);
    let me = std::process::id() as i32;
    assert!(snap.apps.iter().any(|a| a.pids.contains(&me)));
    assert!(snap.system_bucket_bytes <= used);
}

fn cpu_time_ms() -> f64 {
    let mut ru = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `ru` is a writable rusage; RUSAGE_SELF only reads our own usage.
    let rc = unsafe { libc::getrusage(libc::RUSAGE_SELF, ru.as_mut_ptr()) };
    assert_eq!(rc, 0);
    // SAFETY: getrusage returned 0, so it filled the struct.
    let ru = unsafe { ru.assume_init() };
    let ms = |t: libc::timeval| t.tv_sec as f64 * 1000.0 + t.tv_usec as f64 / 1000.0;
    ms(ru.ru_utime) + ms(ru.ru_stime)
}

/// AC-9 / AC-14: every row, then every readable pid with its responsible pid and path.
#[test]
#[ignore = "agent check: grouping dump"]
fn dump_snapshot() {
    let used = used_bytes();
    let mut sampler = ProcessSampler::new().expect("sampler");
    let snap = refresh_after(&mut sampler, Duration::from_millis(300), used);
    let readable: u64 = snap.apps.iter().map(|a| a.memory_bytes).sum();
    println!(
        "TOTALS used={used} readable_sum={readable} bucket={} readable={} unreadable={} apps={}",
        snap.system_bucket_bytes,
        snap.readable_count,
        snap.unreadable_count,
        snap.apps.len()
    );
    for a in &snap.apps {
        println!(
            "ROW\t{}\t{}\t{}\t{}\t{:.2}\t{:?}",
            a.key, a.name, a.own_row, a.memory_bytes, a.cpu_pct, a.pids
        );
    }
    let mut pids: Vec<_> = sampler.pid_meta.iter().collect();
    pids.sort_by_key(|(pid, _)| **pid);
    for (pid, meta) in pids {
        let path = meta.path.as_deref().map(|p| p.display().to_string());
        println!(
            "PID\t{pid}\t{:?}\t{}",
            meta.responsible,
            path.unwrap_or_default()
        );
    }
}

/// AC-10: CPU from `accumulated_cpu_time()` deltas, including a stopped process.
#[test]
#[ignore = "agent check: spawns `yes` for ~8 s"]
fn busy_child_cpu() {
    let mut child = Command::new("/usr/bin/yes")
        .stdout(Stdio::null())
        .spawn()
        .expect("spawn yes");
    let pid = child.id() as i32;
    let used = used_bytes();
    let mut sampler = ProcessSampler::new().expect("sampler");
    let raw_of = |s: &ProcessSampler| s.pid_meta.get(&pid).map(|m| m.last_raw).unwrap();
    let two_s = Duration::from_secs(2);
    refresh_after(&mut sampler, two_s, used);
    let snap = refresh_after(&mut sampler, two_s, used);
    let raw = raw_of(&sampler);
    let row = snap
        .apps
        .iter()
        .find(|a| a.pids.contains(&pid))
        .expect("row");
    println!(
        "busy: raw={raw:.1} row={} cpu_pct={:.2} pids={:?}",
        row.key, row.cpu_pct, row.pids
    );
    let result = std::panic::catch_unwind(|| {
        assert!((80.0..=110.0).contains(&raw), "raw {raw}");
        if row.pids == [pid] {
            let expected = raw / sampler.logical_cpus as f32;
            assert!(
                (row.cpu_pct - expected).abs() <= 2.0,
                "{} vs {expected}",
                row.cpu_pct
            );
        }
    });
    // SAFETY: plain signal to our own child.
    unsafe { libc::kill(pid, libc::SIGSTOP) };
    refresh_after(&mut sampler, two_s, used);
    refresh_after(&mut sampler, two_s, used);
    let stopped = raw_of(&sampler);
    println!("stopped: raw={stopped:.2}");
    let _ = child.kill();
    let _ = child.wait();
    result.unwrap();
    assert!(stopped < 1.0, "stopped raw {stopped}");
}

/// AC-5 (exec): a pid first seen before its `exec` gets its new path on the
/// next refresh; exec keeps the pid and start time.
#[test]
#[ignore = "agent check: spawns `sh` that execs `/bin/sleep` (~1.5 s)"]
fn exec_updates_the_cached_path() {
    let mut child = Command::new("/bin/sh")
        .args(["-c", "sleep 0.5; exec /bin/sleep 5"])
        .spawn()
        .expect("spawn sh");
    let pid = child.id() as i32;
    let used = used_bytes();
    let mut sampler = ProcessSampler::new().expect("sampler");
    let path_of = |s: &ProcessSampler| s.pid_meta.get(&pid).and_then(|m| m.path.clone());
    let start_of = |s: &ProcessSampler| s.pid_meta.get(&pid).map(|m| m.start);
    let before = path_of(&sampler);
    let start_before = start_of(&sampler);
    refresh_after(&mut sampler, Duration::from_millis(1000), used);
    let after = path_of(&sampler);
    let start_after = start_of(&sampler);
    let _ = child.kill();
    let _ = child.wait();
    println!("exec: before={before:?} after={after:?}");
    assert!(before.is_some(), "the shell was enumerated before its exec");
    assert_ne!(before.as_deref(), Some(std::path::Path::new("/bin/sleep")));
    assert_eq!(start_before, start_after, "exec keeps the start time");
    assert_eq!(after.as_deref(), Some(std::path::Path::new("/bin/sleep")));
}

/// AC-11: CPU time per refresh from `getrusage(RUSAGE_SELF)` deltas.
#[test]
#[ignore = "agent check: ~20 s"]
fn process_refresh_cost() {
    let used = used_bytes();
    let c0 = cpu_time_ms();
    let mut sampler = ProcessSampler::new().expect("sampler");
    let snap = refresh_after(&mut sampler, Duration::from_millis(250), used);
    let cold = cpu_time_ms() - c0;
    let count = sampler.pid_meta.len();
    let mut costs = Vec::new();
    for _ in 0..10 {
        sleep(Duration::from_secs(2));
        let c = cpu_time_ms();
        sampler.refresh(used).expect("refresh");
        costs.push(cpu_time_ms() - c);
    }
    let mut sorted = costs.clone();
    sorted.sort_by(f64::total_cmp);
    let median = (sorted[4] + sorted[5]) / 2.0;
    let max = sorted[9];
    println!(
        "COST processes={count} apps={} cold_ms={cold:.1} steady_ms={costs:.1?} median_ms={median:.1} max_ms={max:.1} bundles={}",
        snap.apps.len(),
        sampler.bundles.len()
    );
    assert!(median <= 35.0, "median {median}");
    assert!(cold <= 300.0, "cold {cold}");
}

/// Stand-in for AC-13 until SPEC-0006 can force the 5 s cadence: 240 refreshes
/// (the 20 min of AC-13 at 5 s) back to back, own footprint before and after.
#[test]
#[ignore = "agent check: ~60 s"]
fn refresh_memory_growth() {
    let me = std::process::id() as i32;
    let fp = || match super::ffi::footprint(me) {
        super::group::Footprint::Read(n) => n,
        other => panic!("{other:?}"),
    };
    let used = used_bytes();
    let mut sampler = ProcessSampler::new().expect("sampler");
    for _ in 0..20 {
        refresh_after(&mut sampler, Duration::from_millis(210), used);
    }
    let before = fp();
    for _ in 0..240 {
        refresh_after(&mut sampler, Duration::from_millis(210), used);
    }
    let after = fp();
    let growth = after as i64 - before as i64;
    println!(
        "GROWTH before={before} after={after} growth={growth} bundles={}",
        sampler.bundles.len()
    );
    assert!(growth < 5 << 20, "grew {growth} bytes");
}
