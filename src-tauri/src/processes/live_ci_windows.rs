//! What only a real Windows can show about the snapshot (SPEC-0032 AC-3). CI
//! runs it with `cargo test -- --ignored live_ci`. It prints counts and sizes,
//! never a user's name or path, and ends only the programs that it started.

use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::ffi::{self, NtList};
use super::nt_windows::NtProc;
use super::place::SELF_KEY;
use super::sampler::{ProcessSampler, Source, folders};
use super::{AppUsage, ProcessSnapshot, names_windows};

const MB: f64 = 1024.0 * 1024.0;
/// Memory that a test takes, so that small differences do not matter.
const FILLED: usize = 64 << 20;

fn me() -> i32 {
    i32::try_from(std::process::id()).unwrap()
}

fn find(list: &[NtProc], pid: i32) -> &NtProc {
    list.iter().find(|p| p.pid == pid).expect("in the list")
}

/// `a` and `b` were read moments apart.
fn close(a: u64, b: u64) -> bool {
    a > 0 && b > 0 && a.abs_diff(b) as f64 <= 0.2 * a.max(b) as f64
}

#[test]
#[ignore = "real computer: CI"]
fn own_entry_matches_the_documented_calls() {
    let mut source = NtList::new();
    let before = find(&source.read().expect("the list"), me()).private_bytes;
    let filled = vec![1u8; FILLED];
    let list = source.read().expect("the list");
    let own = find(&list, me());
    assert_eq!(Some(own.start), ffi::own_start());
    assert_eq!(Some(own.session), ffi::session(me()));
    let exe = std::env::current_exe().unwrap();
    let file = exe.file_name().unwrap().to_string_lossy().to_lowercase();
    assert_eq!(own.name.to_lowercase(), file);

    let documented = ffi::documented().expect("the documented calls");
    let same = find(&documented, me());
    assert_eq!((own.ppid, own.start), (same.ppid, same.start));
    let (a, b) = (own.private_bytes.unwrap(), same.private_bytes.unwrap());
    println!(
        "own private working set: list {:.1} MB, documented {:.1} MB; working set {:.1} and {:.1} MB",
        a as f64 / MB,
        b as f64 / MB,
        own.working_set as f64 / MB,
        same.working_set as f64 / MB
    );
    assert!(close(a, b) && close(own.working_set, same.working_set));
    assert!(close(a - before.unwrap(), FILLED as u64), "in bytes");
    drop(std::hint::black_box(filled));
    assert!(own.cpu_100ns <= same.cpu_100ns, "time only grows");
}

/// Every offset, over every process that both ways can read.
#[test]
#[ignore = "real computer: CI"]
fn the_whole_list_matches_the_documented_calls() {
    let list = NtList::new().read().expect("the list");
    let documented = ffi::documented().expect("the documented calls");
    let by_pid: HashMap<i32, &NtProc> = documented.iter().map(|p| (p.pid, p)).collect();
    let pairs: Vec<(&NtProc, &NtProc)> = list
        .iter()
        .filter_map(|p| Some((p, *by_pid.get(&p.pid)?)))
        .filter(|(a, b)| b.start != 0 && a.start == b.start)
        .collect();
    let near =
        |a: Option<u64>, b: Option<u64>| a.zip(b).is_some_and(|(a, b)| a == b || close(a, b));
    let memory = pairs
        .iter()
        .filter(|(a, b)| near(a.private_bytes, b.private_bytes));
    let memory = memory.count();
    println!(
        "{} processes in the list, {} from the documented calls, {} compared, {memory} with the same memory",
        list.len(),
        documented.len(),
        pairs.len()
    );
    assert!(list.len() > 20 && pairs.len() > 10);
    for (a, b) in &pairs {
        assert_eq!((a.ppid, a.session), (b.ppid, b.session), "pid {}", a.pid);
        assert_eq!(
            a.name.to_lowercase(),
            b.name.to_lowercase(),
            "pid {}",
            a.pid
        );
    }
    // Some programs start or stop working between the two reads.
    assert!(memory * 10 >= pairs.len() * 8);
}

#[test]
#[ignore = "real computer: CI"]
fn a_small_buffer_grows() {
    let mut small = NtList::with_buffer(1024);
    let list = small.read().expect("the second try is large enough");
    find(&list, me());
    find(&small.read().expect("and is kept"), me());
}

#[test]
#[ignore = "real computer: CI"]
fn whose_processes() {
    let list = NtList::new().read().expect("the list");
    let own = ffi::identity(find(&list, me()));
    assert!(own.ours && ffi::ours(me()));
    let exe = std::env::current_exe().unwrap();
    let path = own.path.expect("our own path");
    assert!(path.eq_ignore_ascii_case(&exe.to_string_lossy()));
    assert_eq!(own.app_id, None);

    // Pid 4 is the kernel; the others run as SYSTEM.
    assert!(!ffi::ours(4) && !ffi::identity(find(&list, 4)).ours);
    for name in ["services.exe", "lsass.exe", "wininit.exe"] {
        let p = list.iter().find(|p| p.name.eq_ignore_ascii_case(name));
        let p = p.unwrap_or_else(|| panic!("{name} runs on every Windows"));
        assert!(!ffi::identity(p).ours && !ffi::ours(p.pid), "{name}");
    }
    // A pid that names another process by now.
    let mut other = find(&list, me()).clone();
    other.start += 1;
    assert_eq!(ffi::identity(&other), ffi::Identity::default());
    let ours = list.iter().filter(|p| ffi::identity(p).ours).count();
    println!("{ours} of {} processes are ours", list.len());
    assert!(ours > 0 && ours < list.len());
}

#[test]
#[ignore = "real computer: CI"]
fn names_of_programs() {
    let windows = ffi::windows_folder().expect("the Windows folder");
    for file in [r"explorer.exe", r"System32\cmd.exe", r"System32\ping.exe"] {
        let name = names_windows::description(&format!(r"{windows}\{file}"));
        println!("{file}: {name:?}");
        assert!(name.is_some_and(|name| !name.trim().is_empty()), "{file}");
    }
    assert_eq!(
        names_windows::description(&format!(r"{windows}\none.exe")),
        None
    );
    assert_eq!(
        names_windows::description(&format!(r"{windows}\win.ini")),
        None
    );
    assert_eq!(
        names_windows::of_package("Nobody.Nothing_0000000000000!App"),
        None
    );
    // Part of every Windows with a desktop, but not promised: only shown.
    let settings =
        "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
    println!("a package: {:?}", names_windows::of_package(settings));
    assert!(folders().is_some());
    println!("{} processors", ffi::logical_cpus().expect("a count"));
}

fn row<'a>(snap: &'a ProcessSnapshot, key: &str) -> Option<&'a AppUsage> {
    snap.apps.iter().find(|a| a.key == key)
}

fn next(sampler: &mut ProcessSampler) -> ProcessSnapshot {
    std::thread::sleep(Duration::from_millis(250));
    sampler.refresh(8 << 30).expect("a snapshot")
}

const PING: &str = r"own:exe:%systemroot%\system32\ping.exe";

/// `ping` in a command window: it answers to itself and ends after some seconds.
fn ping_in_a_terminal() -> Child {
    let mut cmd = Command::new("cmd");
    cmd.args(["/c", "ping", "-n", "10", "127.0.0.1"]);
    cmd.stdout(Stdio::null()).spawn().unwrap()
}

#[test]
#[ignore = "real computer: CI"]
fn rows_of_a_real_computer() {
    let mut source = Source::new().expect("a source");
    assert!(matches!(source, Source::List(_)), "no fallback here");
    assert!(source.read().is_some());

    let mut sampler = ProcessSampler::new().expect("a sampler");
    let mut child = ping_in_a_terminal();
    let mut looks = (0..24).map(|_| next(&mut sampler));
    let snap = looks.find(|snap| row(snap, PING).is_some());
    let snap = snap.expect("the ping row");
    drop(looks);
    println!(
        "{} rows, {} readable, {} unreadable",
        snap.apps.len(),
        snap.readable_count,
        snap.unreadable_count
    );
    assert!(snap.readable_count > 0 && snap.unreadable_count > 0);
    let own = row(&snap, SELF_KEY).expect("Breathbar's row");
    assert!(own.pids.contains(&me()) && own.memory_bytes > 0);
    let ping = row(&snap, PING).unwrap();
    assert!(ping.own_row && ping.name.eq_ignore_ascii_case("ping"));
    child.wait().unwrap();
    let snap = next(&mut sampler);
    assert!(row(&snap, PING).is_none());

    // One busy second is one core, less what a busy computer takes away.
    let until = Instant::now() + Duration::from_secs(1);
    while Instant::now() < until {
        std::hint::spin_loop();
    }
    let snap = sampler.refresh(8 << 30).expect("a snapshot");
    let cores = row(&snap, SELF_KEY).unwrap().cpu_pct * snap.logical_cpus as f32 / 100.0;
    println!("a busy second: {cores:.2} cores of {}", snap.logical_cpus);
    assert!((0.3..1.5).contains(&cores));
}

/// The budget of §3.12 is 50 ms on a real computer; here only the order counts.
#[test]
#[ignore = "real computer: CI"]
fn cost_of_a_refresh() {
    let mut sampler = ProcessSampler::new().expect("a sampler");
    let mut took: Vec<Duration> = (0..15).map(|_| next(&mut sampler).at.elapsed()).collect();
    println!("first refresh {:.1} ms", took[0].as_secs_f64() * 1000.0);
    took.sort_unstable();
    println!("median refresh {:.1} ms", took[7].as_secs_f64() * 1000.0);
    assert!(took[7] < Duration::from_millis(500));
}
