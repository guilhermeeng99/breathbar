//! AC-3: table-driven tests for `group.rs` with a fake `BundleLookup`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::group::{
    BundleLookup, BundleMeta, Footprint, GroupTotals, RawProc, Responsible, ancestors, group,
};
use super::{AppUsage, ProcessSnapshot};

const CHROME: &str = "/Applications/Google Chrome.app";
const CHROME_HELPERS: &str = "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Versions/1/Helpers";
const TERMINAL: &str = "/System/Applications/Utilities/Terminal.app";
const VSCODE: &str = "/Applications/Visual Studio Code.app";
const XCODE: &str = "/Applications/Xcode.app";
const CLAUDE_CLI: &str = "/Users/u/.local/share/claude-code-fixed/a/claude.app";
const ELECTRON: &str = "/Users/u/app/node_modules/electron/dist/Electron.app";
const WEBCONTENT: &str = "/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent";
const MB: u64 = 1 << 20;

struct Fake(HashMap<PathBuf, BundleMeta>);

impl BundleLookup for Fake {
    fn meta(&mut self, bundle: &Path) -> BundleMeta {
        self.0.get(bundle).cloned().unwrap_or_else(|| BundleMeta {
            id: None,
            name: bundle.file_stem().unwrap().to_string_lossy().into_owned(),
        })
    }
}

fn fake() -> Fake {
    let entries = [
        (CHROME, Some("com.google.Chrome"), "Google Chrome"),
        (TERMINAL, Some("com.apple.Terminal"), "Terminal"),
        (VSCODE, Some("com.microsoft.VSCode"), "Code"),
        (XCODE, Some("com.apple.dt.Xcode"), "Xcode"),
        (CLAUDE_CLI, Some("com.anthropic.claude-code"), "Claude Code"),
        (ELECTRON, Some("com.github.Electron"), "Electron"),
        ("/Applications/NoId.app", None, "No Id"),
    ];
    Fake(
        entries
            .into_iter()
            .map(|(p, id, name)| {
                let meta = BundleMeta {
                    id: id.map(str::to_owned),
                    name: name.into(),
                };
                (PathBuf::from(p), meta)
            })
            .collect(),
    )
}

fn proc_(pid: i32, path: &str, responsible: Responsible) -> RawProc {
    RawProc {
        pid,
        start: 1_000 + pid as u64,
        ppid: Some(1),
        path: (!path.is_empty()).then(|| PathBuf::from(path)),
        responsible,
        footprint: Footprint::Read(10 * MB),
        cpu_raw: 0.0,
        name: Path::new(path)
            .file_name()
            .map_or("noname".into(), |n| n.to_string_lossy().into_owned()),
    }
}

fn run(procs: &[RawProc]) -> (Vec<AppUsage>, GroupTotals) {
    group(procs, 100_000 * MB, 10, &mut fake())
}

fn row_of(apps: &[AppUsage], pid: i32) -> &AppUsage {
    apps.iter()
        .find(|a| a.pids.contains(&pid))
        .expect("pid in a row")
}

fn chrome_like(resp: impl Fn(i32) -> Responsible) -> Vec<RawProc> {
    vec![
        proc_(
            100,
            &format!("{CHROME}/Contents/MacOS/Google Chrome"),
            resp(100),
        ),
        proc_(
            101,
            &format!(
                "{CHROME_HELPERS}/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)"
            ),
            resp(101),
        ),
        proc_(
            102,
            &format!(
                "{CHROME_HELPERS}/Google Chrome Helper (GPU).app/Contents/MacOS/Google Chrome Helper (GPU)"
            ),
            resp(102),
        ),
    ]
}

#[test]
fn chrome_helpers_group_through_the_responsible_pid() {
    let (apps, _) = run(&chrome_like(|_| Responsible::Pid(100)));
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].key, "com.google.chrome");
    assert_eq!(apps[0].name, "Google Chrome");
    assert_eq!(apps[0].pids, vec![100, 101, 102]);
    assert_eq!(apps[0].memory_bytes, 30 * MB);
}

#[test]
fn chrome_helpers_without_the_spi_use_the_outermost_app() {
    let (apps, _) = run(&chrome_like(|_| Responsible::Unsupported));
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].bundle_path.as_deref(), Some(Path::new(CHROME)));
    assert_eq!(apps[0].pids, vec![100, 101, 102]);
}

#[test]
fn unknown_responsible_walks_the_parent_chain() {
    let mut child = proc_(200, "/usr/libexec/helperd", Responsible::Unknown);
    child.ppid = Some(100);
    let (apps, _) = run(&[
        proc_(
            100,
            &format!("{CHROME}/Contents/MacOS/Google Chrome"),
            Responsible::Pid(100),
        ),
        child,
    ]);
    assert_eq!(row_of(&apps, 200).key, "com.google.chrome");
}

#[test]
fn the_parent_walk_stops_on_a_cycle_and_after_32_hops() {
    let mut a = proc_(300, "/usr/bin/a", Responsible::Unknown);
    let mut b = proc_(301, "/usr/bin/b", Responsible::Unknown);
    a.ppid = Some(301);
    b.ppid = Some(300);
    let pair = [a, b];
    let (apps, _) = run(&pair);
    assert_eq!(row_of(&apps, 300).key, "exe:/usr/bin/a");
    // The walk visits 301 once, then stops at the repeated 300.
    let by_pid: HashMap<i32, &RawProc> = pair.iter().map(|p| (p.pid, p)).collect();
    let visited: Vec<i32> = ancestors(&by_pid, &pair[0]).map(|p| p.pid).collect();
    assert_eq!(visited, vec![301]);

    // A chain 400 → 401 → … → 440, where only 440 is inside an app: 40 hops away.
    let mut chain: Vec<RawProc> = (400..440)
        .map(|pid| {
            let mut p = proc_(pid, "/usr/bin/x", Responsible::Unknown);
            p.ppid = Some(pid + 1);
            p
        })
        .collect();
    chain.push(proc_(
        440,
        &format!("{CHROME}/Contents/MacOS/Google Chrome"),
        Responsible::Pid(440),
    ));
    let (apps, _) = run(&chain);
    assert_eq!(row_of(&apps, 400).key, "exe:/usr/bin/x");
    // 439 is one hop away, 408 exactly 32, 407 is 33.
    assert_eq!(row_of(&apps, 439).key, "com.google.chrome");
    assert_eq!(row_of(&apps, 408).key, "com.google.chrome");
    assert_eq!(row_of(&apps, 407).key, "exe:/usr/bin/x");
}

#[test]
fn a_disclaimed_cli_stays_standalone() {
    let mut cli = proc_(500, "/usr/local/bin/agent", Responsible::Pid(500));
    cli.ppid = Some(100);
    let (apps, _) = run(&[
        proc_(
            100,
            &format!("{CHROME}/Contents/MacOS/Google Chrome"),
            Responsible::Pid(100),
        ),
        cli,
    ]);
    let row = row_of(&apps, 500);
    assert_eq!(row.key, "exe:/usr/local/bin/agent");
    assert!(!row.own_row);
}

#[test]
fn bundle_without_id_and_process_without_path() {
    let (apps, _) = run(&[
        proc_(
            1300,
            "/Applications/NoId.app/Contents/MacOS/NoId",
            Responsible::Pid(1300),
        ),
        proc_(1301, "", Responsible::Pid(1301)),
    ]);
    assert_eq!(row_of(&apps, 1300).key, "bundle:/Applications/NoId.app");
    assert_eq!(row_of(&apps, 1300).name, "No Id");
    assert_eq!(row_of(&apps, 1301).key, "name:noname");
}

#[test]
fn unreadable_and_gone_are_counted_and_in_no_row() {
    let mut root = proc_(1400, "/usr/sbin/rootd", Responsible::Unknown);
    root.footprint = Footprint::Unreadable;
    let mut gone = proc_(1401, "/usr/bin/gone", Responsible::Pid(1401));
    gone.footprint = Footprint::Gone;
    let ok = proc_(1402, "/usr/bin/ok", Responsible::Pid(1402));
    let (apps, totals) = run(&[root, gone, ok]);
    assert_eq!((totals.readable_count, totals.unreadable_count), (1, 1));
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].pids, vec![1402]);
}

#[test]
fn system_bucket_and_sum_of_rows() {
    let procs = chrome_like(|_| Responsible::Pid(100));
    let (apps, totals) = group(&procs, 100 * MB, 10, &mut fake());
    assert_eq!(totals.system_bucket_bytes, 70 * MB);
    let sum: u64 = apps.iter().map(|a| a.memory_bytes).sum();
    assert_eq!(sum, totals.readable_bytes);
    let (_, totals) = group(&procs, 20 * MB, 10, &mut fake());
    assert_eq!(totals.system_bucket_bytes, 0);
}

#[test]
fn cpu_is_divided_by_logical_cpus_and_clamped() {
    let mut procs = chrome_like(|_| Responsible::Pid(100));
    procs[0].cpu_raw = 150.0;
    procs[1].cpu_raw = 100.0;
    let (apps, _) = run(&procs);
    assert!((apps[0].cpu_pct - 25.0).abs() < 1e-4);
    procs[0].cpu_raw = 5000.0;
    let (apps, _) = run(&procs);
    assert_eq!(apps[0].cpu_pct, 100.0);
}

#[test]
fn the_sort_is_total() {
    let mut procs = vec![
        proc_(1500, "/usr/bin/b", Responsible::Pid(1500)),
        proc_(1501, "/usr/bin/a", Responsible::Pid(1501)),
        proc_(1502, "/usr/bin/c", Responsible::Pid(1502)),
        proc_(1503, "/usr/bin/big", Responsible::Pid(1503)),
    ];
    procs[2].cpu_raw = 50.0;
    procs[3].footprint = Footprint::Read(99 * MB);
    let (apps, _) = run(&procs);
    let keys: Vec<_> = apps.iter().map(|a| a.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "exe:/usr/bin/big",
            "exe:/usr/bin/c",
            "exe:/usr/bin/a",
            "exe:/usr/bin/b"
        ]
    );
}

#[test]
fn top_helpers_with_fewer_than_five_apps() {
    let mut procs = vec![
        proc_(1600, "/usr/bin/a", Responsible::Pid(1600)),
        proc_(1601, "/usr/bin/b", Responsible::Pid(1601)),
    ];
    procs[1].cpu_raw = 30.0;
    procs[0].footprint = Footprint::Read(50 * MB);
    let (apps, totals) = run(&procs);
    let snap = ProcessSnapshot {
        at: Instant::now(),
        apps,
        system_bucket_bytes: totals.system_bucket_bytes,
        readable_count: totals.readable_count,
        unreadable_count: totals.unreadable_count,
        logical_cpus: 10,
        present_system: Vec::new(),
    };
    assert_eq!(snap.top_by_memory(5).len(), 2);
    assert_eq!(snap.top_by_memory(5)[0].key, "exe:/usr/bin/a");
    let by_cpu = snap.top_by_cpu(5);
    assert_eq!(by_cpu.len(), 2);
    assert_eq!(by_cpu[0].key, "exe:/usr/bin/b");
    assert!((snap.readable_cpu_pct() - 3.0).abs() < 1e-4);
}

#[path = "host_tests.rs"]
mod host_cases;

/// SPEC-0011 AC-1: per-process rows are sorted, match `pids` and sum to the row.
#[test]
fn process_rows_are_sorted_named_and_sum_to_the_row() {
    let mut procs = chrome_like(|_| Responsible::Pid(100));
    procs[0].footprint = Footprint::Read(5 * MB);
    procs[1].footprint = Footprint::Read(40 * MB);
    procs[2].footprint = Footprint::Read(5 * MB);
    procs[2].cpu_raw = 50.0;
    let mut nameless = proc_(103, "", Responsible::Unknown);
    nameless.name = "worker".into();
    nameless.footprint = Footprint::Read(5 * MB);
    procs.push(nameless);
    let (apps, _) = run(&procs);
    for app in &apps {
        let mut pids: Vec<i32> = app.processes.iter().map(|p| p.pid).collect();
        pids.sort_unstable();
        assert_eq!(pids, app.pids, "{}", app.key);
        let sum: u64 = app.processes.iter().map(|p| p.memory_bytes).sum();
        assert_eq!(sum, app.memory_bytes, "{}", app.key);
        assert!(
            app.processes
                .windows(2)
                .all(|w| super::aggregate::proc_order(&w[0], &w[1]).is_lt())
        );
    }
    let chrome = row_of(&apps, 101);
    let order: Vec<(i32, &str)> = chrome
        .processes
        .iter()
        .map(|p| (p.pid, p.name.as_str()))
        .collect();
    assert_eq!(
        order,
        vec![
            (101, "Google Chrome Helper (Renderer)"),
            (102, "Google Chrome Helper (GPU)"),
            (100, "Google Chrome"),
        ]
    );
    // 50% of one core on 10 logical CPUs.
    assert!((chrome.processes[1].cpu_pct - 5.0).abs() < 1e-4);
    let standalone = row_of(&apps, 103);
    assert_eq!(standalone.processes[0].name, "worker");
}
