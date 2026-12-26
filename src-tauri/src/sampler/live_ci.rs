//! What only a real computer can show (SPEC-0031, AC-8): our numbers beside those
//! of the system's own tools. CI runs these with
//! `cargo test -- --ignored live_ci --nocapture --test-threads=1`. They print
//! numbers and the names of our own tables, never a user's name or path.

use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

use super::cpu::CpuReader;
use super::memory::MemoryReader;
use super::{MemorySample, system, volume};
use crate::health::causes::DICTIONARY;

const MB: u64 = 1_000_000;
/// Other programs of the runner use memory and disk between two reads.
const SLACK: u64 = 1_000 * MB;

fn near(what: &str, ours: u64, theirs: u64, slack: u64) {
    println!("live_ci {what}: ours={ours} theirs={theirs}");
    assert!(ours.abs_diff(theirs) <= slack, "{what}: {ours} / {theirs}");
}

fn memory() -> MemorySample {
    let (m, _) = MemoryReader::new().unwrap().read(Instant::now()).unwrap();
    println!(
        "live_ci memory: level={:?} used={}% of {} MB, swap {} of {} MB",
        m.pressure,
        m.pressure_pct,
        m.total / MB,
        m.swap_used / MB,
        m.swap_total / MB
    );
    m
}

/// The output of one of the system's own tools.
fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().unwrap();
    assert!(out.status.success(), "{program}: {}", out.status);
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// All processors busy for 3 s, by threads that end here.
#[test]
#[ignore = "real computer: CI"]
fn cpu_follows_the_load() {
    let mut cpu = CpuReader::new();
    cpu.rebaseline().unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let quiet = cpu.read().unwrap();
    let end = Instant::now() + Duration::from_secs(3);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            s.spawn(|| {
                let mut n = 0u64;
                while Instant::now() < end {
                    n = black_box(n.wrapping_add(1));
                }
            });
        }
    });
    let busy = cpu.read().unwrap();
    println!("live_ci cpu: quiet={quiet:.1}% busy={busy:.1}%");
    assert!(busy >= 70.0, "{busy}");
    // Two reads right after each other: too short, so the value stays.
    assert_eq!(cpu.read().unwrap(), busy);
}

#[test]
#[ignore = "real computer: CI"]
fn clocks() {
    let (sys, _) = system::read(None).unwrap();
    let asleep = system::time_asleep().unwrap();
    println!(
        "live_ci clocks: uptime={}s asleep={asleep:?} low_power={}",
        sys.uptime_secs, sys.low_power
    );
    // A CI computer never sleeps: a difference would be read as a wake.
    std::thread::sleep(Duration::from_secs(2));
    let later = system::time_asleep().unwrap();
    assert!(later.abs_diff(asleep) < Duration::from_millis(100));
}

#[cfg(target_os = "windows")]
mod windows_only {
    use std::path::Path;

    use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};

    use super::super::{frontmost, memory, pdh_windows::PagesOutput};
    use super::*;

    /// One number from Windows' own management data.
    fn ask(expression: &str) -> u64 {
        let args = ["-NoProfile", "-NonInteractive", "-Command", expression];
        let text = run("powershell.exe", &args);
        let text = text.trim();
        text.parse()
            .unwrap_or_else(|e| panic!("{expression}: {text:?} ({e})"))
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn live_memory_and_commit() {
        let sample = super::memory();
        let (m, load) = memory::status().unwrap();
        let mut info = PERFORMANCE_INFORMATION::default();
        let size = size_of::<PERFORMANCE_INFORMATION>() as u32;
        // SAFETY: `info` is valid for the call, with its size.
        unsafe { GetPerformanceInfo(&mut info, size) }.unwrap();
        let bytes = |pages: usize| pages as u64 * info.PageSize as u64;
        near("total", m.total, bytes(info.PhysicalTotal), 0);
        near(
            "available",
            m.available,
            bytes(info.PhysicalAvailable),
            SLACK,
        );
        near(
            "commit limit",
            m.commit_limit,
            bytes(info.CommitLimit),
            SLACK,
        );
        let left = bytes(info.CommitLimit - info.CommitTotal);
        near("commit left", m.commit_left, left, SLACK);
        near("page size", memory::page_size(), info.PageSize as u64, 0);
        let used = 100 - m.available * 100 / m.total;
        near("load", load.into(), used, 2);
        // MiB of all page files.
        let files = "[uint64]((Get-CimInstance Win32_PageFileUsage | \
                     Measure-Object AllocatedBaseSize -Sum).Sum)";
        near("page files", sample.swap_total, ask(files) << 20, 64 << 20);
    }

    /// The counter grows, so the second source must be between two of our reads.
    #[test]
    #[ignore = "real computer: CI"]
    fn live_swapout_counter() {
        let counter = PagesOutput::open().unwrap();
        let before = counter.read().unwrap();
        let theirs = ask("(Get-CimInstance Win32_PerfRawData_PerfOS_Memory).PagesOutputPersec");
        let start = Instant::now();
        let after = counter.read().unwrap();
        println!("live_ci pages output: {before} <= {theirs} <= {after}");
        println!("live_ci one counter read: {:?}", start.elapsed());
        assert!(before <= theirs && theirs <= after);
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn live_drive() {
        let (capacity, available) = volume::read().unwrap();
        let disk = "Get-CimInstance Win32_LogicalDisk -Filter \"DeviceID='$env:SystemDrive'\"";
        near("capacity", capacity, ask(&format!("({disk}).Size")), 0);
        let free = ask(&format!("({disk}).FreeSpace"));
        near("available", available, free, SLACK);
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn live_app_in_front() {
        println!("live_ci front: {:?}", frontmost::front());
        // Asked at every fast read, so its cost matters. 1 = not locked.
        let start = Instant::now();
        let flags = frontmost::session_flags();
        println!("live_ci session flags: {flags:?} in {:?}", start.elapsed());
        assert!(flags.is_ok(), "{flags:?}");
    }

    /// For the names of §3.9 that nobody has seen yet.
    #[test]
    #[ignore = "real computer: CI"]
    fn live_cause_names() {
        let root = std::env::var("SystemRoot").unwrap();
        for name in DICTIONARY
            .iter()
            .flat_map(|e| [e.measured, e.presence].concat())
        {
            let found = [
                "System32",
                "servicing",
                r"Microsoft.NET\Framework64\v4.0.30319",
            ]
            .iter()
            .any(|dir| Path::new(&root).join(dir).join(name).is_file());
            println!(
                "live_ci cause {name}: {}",
                if found { "a file" } else { "-" }
            );
        }
    }
}

#[cfg(target_os = "linux")]
mod linux_only {
    use std::path::Path;

    use super::super::{frontmost, worker};
    use super::*;

    fn numbers(line: &str) -> Vec<u64> {
        line.split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect()
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn live_memory_and_swap() {
        let m = super::memory();
        let free = run("free", &["-b", "-w"]);
        let line = |name: &str| numbers(free.lines().find(|l| l.starts_with(name)).unwrap());
        let mem = line("Mem:");
        near("total", m.total, mem[0], 0);
        near("used", m.used, m.total - mem.last().unwrap(), SLACK);
        // Some runners have their swap in zram. That is memory, so we leave it out.
        let columns = ["--show=NAME,SIZE", "--bytes", "--noheadings", "--raw"];
        let zram: u64 = run("swapon", &columns)
            .lines()
            .filter(|l| l.starts_with("/dev/zram"))
            .map(|l| *numbers(l).last().unwrap())
            .sum();
        println!("live_ci zram: {zram}");
        near("swap", m.swap_total + zram, line("Swap:")[0], 0);
        for file in ["/proc/pressure/memory", "/proc/spl/kstat/zfs/arcstats"] {
            println!("live_ci {file}: {}", std::fs::read_to_string(file).is_ok());
        }
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn live_home_volume() {
        let (capacity, available) = volume::read().unwrap();
        let home = std::env::var("HOME").unwrap();
        let df = run("df", &["-B1", "--output=size,avail", &home]);
        let theirs = numbers(df.lines().last().unwrap());
        near("capacity", capacity, theirs[0], 0);
        near("available", available, theirs[1], SLACK);
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn live_priority_is_of_the_thread() {
        // SAFETY: no pointer; 0 is the calling thread.
        let nice = || unsafe { libc::getpriority(libc::PRIO_PROCESS, 0) };
        let before = nice();
        let low = std::thread::spawn(move || {
            assert_eq!(worker::set_utility_qos(), 0);
            nice()
        });
        assert_eq!(low.join().unwrap(), 5);
        assert_eq!(nice(), before, "the other threads keep theirs");
    }

    #[test]
    #[ignore = "real computer: CI"]
    fn live_x11_app_in_front() {
        frontmost::tests::run_x11_child();
    }

    /// For the names of §3.9 that nobody has seen yet.
    #[test]
    #[ignore = "real computer: CI"]
    fn live_cause_names() {
        for name in DICTIONARY
            .iter()
            .flat_map(|e| [e.measured, e.presence].concat())
        {
            let found = ["/usr/bin", "/usr/sbin", "/usr/libexec", "/usr/lib"]
                .iter()
                .any(|dir| Path::new(dir).join(name).is_file());
            println!(
                "live_ci cause {name}: {}",
                if found { "a file" } else { "-" }
            );
        }
    }
}
