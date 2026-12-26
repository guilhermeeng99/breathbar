//! What only a real Linux can show about the snapshot (SPEC-0032 AC-5). CI runs
//! it with `cargo test -- --ignored live_ci`. It prints counts and sizes, never
//! a user's name or path, and ends only the programs that it started.

use std::fs::Permissions;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::aggregate::Footprint;
use super::apps_linux::{AppFolders, roots};
use super::install_linux::Folders;
use super::place::SELF_KEY;
use super::sampler::{Identity, ProcessSampler, System, footprint, identity, stat};
use super::{AppUsage, ProcessSnapshot};

const KB: u64 = 1024;

fn me() -> i32 {
    i32::try_from(std::process::id()).unwrap()
}

fn folder(pid: i32) -> PathBuf {
    PathBuf::from(format!("/proc/{pid}"))
}

fn look(pid: i32) -> Identity {
    let uid = System::read().unwrap().uid;
    identity(&folder(pid), uid).ok().expect("it is running")
}

/// What `command` prints, as a number.
fn number(command: &str, argument: &str) -> u64 {
    let out = Command::new(command).arg(argument).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    text.trim().parse().unwrap()
}

/// A child that ends with the test, also when an assertion fails.
struct Ours(Child);

impl Ours {
    fn start(program: &Path, args: &[&str]) -> Self {
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        Self(command.spawn().unwrap())
    }

    fn pid(&self) -> i32 {
        i32::try_from(self.0.id()).unwrap()
    }
}

impl Drop for Ours {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "real computer: CI"]
fn constants_match_getconf() {
    let system = System::read().unwrap();
    println!(
        "{} ticks/s, {} B pages, {} processors",
        system.ticks_per_second, system.page_bytes, system.logical_cpus
    );
    assert_eq!(system.ticks_per_second, number("getconf", "CLK_TCK"));
    assert_eq!(system.page_bytes, number("getconf", "PAGESIZE"));
    let cpus = number("getconf", "_NPROCESSORS_ONLN");
    assert_eq!(u64::from(system.logical_cpus), cpus);
    assert_eq!(
        system.uid.map(u64::from),
        Some(number("id", "-u")),
        "not root"
    );
}

#[test]
#[ignore = "real computer: CI"]
fn self_process() {
    let system = System::read().unwrap();
    let own = stat(&folder(me())).ok().flatten().expect("our own stat");
    let parent = i32::try_from(std::os::unix::process::parent_id()).unwrap();
    assert_eq!(own.ppid, parent);
    let pid = std::process::id().to_string();
    let ps = Command::new("ps").args(["-o", "tty=", "-p", &pid]).output();
    let terminal = String::from_utf8(ps.unwrap().stdout).unwrap();
    println!("in a terminal: {}", own.tty != 0);
    assert_eq!(own.tty != 0, terminal.trim() != "?");
    // It started after the computer did, and not long ago.
    let uptime = std::fs::read_to_string("/proc/uptime").unwrap();
    let uptime: f64 = uptime.split(' ').next().unwrap().parse().unwrap();
    let age = uptime - own.start as f64 / system.ticks_per_second as f64;
    println!("started {age:.1} s ago");
    assert!((-0.1..3600.0).contains(&age));

    let known = look(me());
    assert!(known.ours);
    println!("our unit is known: {}", known.cgroup.is_some());
    let exe = std::env::current_exe().unwrap().canonicalize().unwrap();
    assert_eq!(known.path.as_deref().map(Path::new), Some(exe.as_path()));

    // The kernel's own sum of the pages that belong to no file, before and after
    // taking some memory, so that small differences do not matter.
    const FILLED: usize = 64 << 20;
    let read = || {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let anon = status.lines().find_map(|l| l.strip_prefix("RssAnon:"));
        let anon = anon.unwrap().trim().trim_end_matches(" kB");
        match footprint(&folder(me()), system.page_bytes) {
            Ok(Footprint::Read(bytes)) => (bytes / KB, anon.parse::<u64>().unwrap()),
            _ => panic!("our own memory"),
        }
    };
    let (before, _) = read();
    let filled = vec![1u8; FILLED];
    let (after, anon) = read();
    println!("own memory {after} kB, RssAnon {anon} kB; before {before} kB");
    assert!(after.abs_diff(anon) <= anon / 5);
    let taken = FILLED as u64 / KB;
    assert!((after - before).abs_diff(taken) <= taken / 5, "in bytes");
    drop(std::hint::black_box(filled));
}

#[test]
#[ignore = "real computer: CI"]
fn the_system_is_not_ours() {
    for pid in [1, 2] {
        assert!(stat(&folder(pid)).ok().flatten().is_some(), "{pid}");
        let known = look(pid);
        assert!(!known.ours && known.path.is_none(), "{pid}");
    }
}

/// A program whose name looks like the end of the name, ended but not yet
/// noticed by its parent, then gone.
#[test]
#[ignore = "real computer: CI"]
fn a_strange_name_and_the_end() {
    let dir = std::env::temp_dir().join(format!("bb-proc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let program = dir.join("a) S 1 (b");
    std::fs::copy("/bin/sh", &program).unwrap();
    let mut child = Ours::start(&program, &["-c", "read x"]);
    let at = folder(child.pid());
    until("its new name", || {
        stat(&at)
            .ok()
            .flatten()
            .is_some_and(|s| s.name == "a) S 1 (b")
    });
    assert_eq!(stat(&at).ok().flatten().unwrap().ppid, me());
    let path = look(child.pid()).path.unwrap();
    assert!(path.ends_with("/a) S 1 (b"));
    // An update replaces the file of a running program.
    std::fs::remove_file(&program).unwrap();
    assert_eq!(look(child.pid()).path.unwrap(), path, "without the mark");

    child.0.kill().unwrap();
    until("dead, not yet noticed", || matches!(stat(&at), Ok(None)));
    child.0.wait().unwrap();
    assert!(stat(&at).is_err(), "gone");
    std::fs::remove_dir_all(&dir).unwrap();
}

fn row<'a>(snap: &'a ProcessSnapshot, key: &str) -> Option<&'a AppUsage> {
    snap.apps.iter().find(|a| a.key == key)
}

fn row_of(snap: &ProcessSnapshot, pid: i32) -> Option<&AppUsage> {
    snap.apps.iter().find(|a| a.pids.contains(&pid))
}

fn next(sampler: &mut ProcessSampler) -> ProcessSnapshot {
    std::thread::sleep(Duration::from_millis(250));
    sampler.refresh(8 << 30).expect("a snapshot")
}

#[test]
#[ignore = "real computer: CI"]
fn rows_of_a_real_computer() {
    let mut sampler = ProcessSampler::new().expect("a sampler");
    let snap = next(&mut sampler);
    println!(
        "{} rows, {} readable, {} unreadable",
        snap.apps.len(),
        snap.readable_count,
        snap.unreadable_count
    );
    assert!(snap.readable_count > 0 && snap.unreadable_count > 0);
    let own = row(&snap, SELF_KEY).expect("Breathbar's row");
    assert!(own.pids.contains(&me()) && own.memory_bytes > 0);

    // One busy second is one core, less what a busy computer takes away.
    let end = Instant::now() + Duration::from_secs(1);
    while Instant::now() < end {
        std::hint::spin_loop();
    }
    let snap = sampler.refresh(8 << 30).expect("a snapshot");
    let cores = row(&snap, SELF_KEY).unwrap().cpu_pct * snap.logical_cpus as f32 / 100.0;
    println!("a busy second: {cores:.2} cores of {}", snap.logical_cpus);
    assert!((0.3..1.5).contains(&cores));
}

/// `exec` keeps the pid and the start but not the program.
#[test]
#[ignore = "real computer: CI"]
fn a_program_that_becomes_another() {
    let mut sampler = ProcessSampler::new().expect("a sampler");
    let args = ["-c", "read x; exec sleep 60"];
    let mut child = Ours::start(Path::new("/bin/sh"), &args);
    let key = |sampler: &mut ProcessSampler, pid| {
        let snap = next(sampler);
        row_of(&snap, pid).map(|r| r.key.clone())
    };
    // Twice: from then on the program is not asked again without a reason.
    let shell = key(&mut sampler, child.pid()).expect("a row");
    assert_eq!(key(&mut sampler, child.pid()), Some(shell.clone()));
    child.0.stdin.take().unwrap().write_all(b"\n").unwrap();
    until("the new program", || {
        let name = stat(&folder(child.pid())).ok().flatten();
        name.is_some_and(|s| s.name == "sleep")
    });
    let sleep = key(&mut sampler, child.pid()).expect("a row");
    assert_ne!(sleep, shell);
    let pid = child.pid();
    drop(child);
    assert_eq!(key(&mut sampler, pid), None);
}

/// Chrome's helpers hide their program like this. Their memory still counts, in
/// the row of the program that started them.
#[test]
#[ignore = "real computer: CI"]
fn a_program_that_hides_its_path() {
    const PR_SET_DUMPABLE: u8 = 4;
    let code = format!(
        "import ctypes, sys\nassert ctypes.CDLL(None).prctl({PR_SET_DUMPABLE}, 0, 0, 0, 0) == 0\nprint('ready', flush=True)\nsys.stdin.read()"
    );
    let mut child = Ours::start(Path::new("/usr/bin/python3"), &["-c", &code]);
    let mut line = String::new();
    let mut out = BufReader::new(child.0.stdout.take().unwrap());
    out.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "ready");
    let known = look(child.pid());
    assert!(known.ours, "the owner is still known");
    assert_eq!(known.path, None, "refused");
    let page = System::read().unwrap().page_bytes;
    let memory = footprint(&folder(child.pid()), page);
    assert!(matches!(memory, Ok(Footprint::Read(bytes)) if bytes > 0));
    let mut sampler = ProcessSampler::new().expect("a sampler");
    let snap = next(&mut sampler);
    assert_eq!(row_of(&snap, child.pid()).expect("a row").key, SELF_KEY);
}

/// The kernel gives a script the name of its file. Two programs that run in one
/// Python have no name, but a row each.
#[test]
#[ignore = "real computer: CI"]
fn programs_of_a_shared_runtime() {
    let dir = std::env::temp_dir().join(format!("bb-scripts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let scripts = ["bb-one", "bb-two"].map(|name| {
        let file = dir.join(name);
        std::fs::write(&file, "#!/bin/sh\nread x\n").unwrap();
        std::fs::set_permissions(&file, Permissions::from_mode(0o755)).unwrap();
        (name, Ours::start(&file, &[]))
    });
    let python = Path::new("/usr/bin/python3");
    let pythons = [(); 2].map(|()| Ours::start(python, &["-c", "input()"]));
    let mut sampler = ProcessSampler::new().expect("a sampler");
    let snap = next(&mut sampler);
    for (name, script) in &scripts {
        let row = row_of(&snap, script.pid()).expect("a row");
        assert_eq!(row.key, format!("name:{name}"));
        assert_eq!(row.processes[0].name, *name);
    }
    for child in &pythons {
        let row = row_of(&snap, child.pid()).expect("a row");
        assert_eq!(row.pids, [child.pid()]);
        assert!(row.name.ends_with(&format!(" ({})", child.pid())));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The entries of this computer, and one that names a program without a path.
#[test]
#[ignore = "real computer: CI"]
fn desktop_entries() {
    let dir = std::env::temp_dir().join(format!("bb-entries-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let text = "[Desktop Entry]\nType=Application\nName=Sleeper\nExec=sleep 1\n";
    std::fs::write(dir.join("org.x.Sleeper.desktop"), text).unwrap();
    let mut roots = roots(|name| std::env::var(name).ok(), None);
    let of_the_system = AppFolders::new(roots.clone(), Vec::new(), Folders::new(None))
        .current()
        .len();
    println!("{of_the_system} desktop entries");
    roots.insert(0, dir.clone());
    let mut folders = AppFolders::new(roots, Vec::new(), Folders::new(None));
    let apps = folders.current();
    assert_eq!(apps.len(), of_the_system + 1);
    let sleep = ["/usr/bin/sleep", "/bin/sleep"]
        .iter()
        .find_map(|p| Path::new(p).canonicalize().ok());
    let found = apps
        .by_program(sleep.unwrap().to_str().unwrap(), &Folders::new(None))
        .unwrap();
    assert_eq!(
        (found.entry.name.as_str(), found.entry.bare),
        ("Sleeper", false)
    );
    std::fs::remove_dir_all(&dir).unwrap();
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
