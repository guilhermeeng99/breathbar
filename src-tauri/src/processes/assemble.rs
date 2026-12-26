//! PURE: from processes with places to the snapshot, off macOS (SPEC-0032 §3.2).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use super::aggregate::{Footprint, GroupTotals, RawProc, aggregate};
use super::place::Place;
use super::runtime::is_runtime_row;
use super::{AppUsage, ProcessSnapshot, present_system};

/// What one refresh read.
pub struct Reading {
    pub started: Instant,
    pub procs: Vec<RawProc>,
    pub places: HashMap<i32, Place>,
    /// The pids that have a window that can be asked to close (§3.6).
    pub windows: HashSet<i32>,
    /// The process list names these by what they run, not by the file of the
    /// runtime: four times `python3.12` tells a person nothing.
    pub names: HashMap<i32, String>,
}

pub fn snapshot(mut read: Reading, used_bytes: u64, logical_cpus: u32) -> ProcessSnapshot {
    let (mut apps, totals) = rows(&mut read, used_bytes, logical_cpus);
    for p in apps.iter_mut().flat_map(|a| &mut a.processes) {
        if let Some(name) = read.names.remove(&p.pid) {
            p.name = name;
        }
    }
    ProcessSnapshot {
        at: read.started,
        apps,
        system_bucket_bytes: totals.system_bucket_bytes,
        readable_count: totals.readable_count,
        unreadable_count: totals.unreadable_count,
        logical_cpus,
        present_system: present_system(&read.procs),
    }
}

/// A process without a row becomes unreadable: its memory then stays in the
/// system row by subtraction, as on macOS.
fn rows(read: &mut Reading, used_bytes: u64, logical_cpus: u32) -> (Vec<AppUsage>, GroupTotals) {
    let Reading {
        procs,
        places,
        windows,
        ..
    } = read;
    for p in procs.iter_mut() {
        if matches!(p.footprint, Footprint::Read(_))
            && !matches!(places.get(&p.pid), Some(Place::App(_)))
        {
            p.footprint = Footprint::Unreadable;
        }
    }
    aggregate(
        procs,
        used_bytes,
        logical_cpus,
        |p| match places.get(&p.pid) {
            Some(Place::App(row)) => (row.clone(), false),
            _ => unreachable!("the loop above made it unreadable"),
        },
        |usage, p| windows.contains(&p.pid) && can_ask(usage),
    )
}

/// The windows of this row are its app's (§3.2). Not so in an own row, or in one
/// that rule 9 made from a runtime that many programs share.
fn can_ask(usage: &AppUsage) -> bool {
    !usage.own_row && !is_runtime_row(&usage.key)
}

/// How many refreshes the line of §3.12 waits for: 10 min with the panel closed.
const COST_SAMPLES: usize = 20;

/// The cost of a refresh, for one line per run: a preview writes no debug lines.
#[derive(Default)]
pub struct Cost {
    took: Vec<Duration>,
    said: bool,
}

impl Cost {
    /// The line, once, after `COST_SAMPLES` refreshes.
    pub fn add(&mut self, took: Duration, snap: &ProcessSnapshot) -> Option<String> {
        if self.said {
            return None;
        }
        self.took.push(took);
        if self.took.len() < COST_SAMPLES {
            return None;
        }
        self.said = true;
        let mut took = std::mem::take(&mut self.took);
        took.sort_unstable();
        Some(format!(
            "processes: median refresh {:.1} ms, {} readable, {} unreadable",
            took[took.len() / 2].as_secs_f64() * 1000.0,
            snap.readable_count,
            snap.unreadable_count
        ))
    }
}

/// Logs one refresh, as macOS does, and the line of `Cost` when it is due.
#[cfg(not(target_os = "macos"))]
pub fn log_refresh(cost: &mut Cost, snap: &ProcessSnapshot) {
    let took = snap.at.elapsed();
    log::debug!(
        "processes: refreshed apps={} readable={} unreadable={} took={}ms",
        snap.apps.len(),
        snap.readable_count,
        snap.unreadable_count,
        took.as_millis()
    );
    if let Some(line) = cost.add(took, snap) {
        log::info!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::aggregate::{Responsible, Row};
    use super::super::place::own_row;
    use super::*;

    const MB: u64 = 1024 * 1024;

    fn proc_(pid: i32, footprint: Footprint, name: &str) -> RawProc {
        RawProc {
            pid,
            start: 7,
            ppid: Some(1),
            path: Some(PathBuf::from(name)),
            responsible: Responsible::Unsupported,
            footprint,
            cpu_raw: 50.0,
            name: name.into(),
        }
    }

    fn row(key: &str) -> Row {
        Row {
            key: key.into(),
            name: key.into(),
            bundle_id: None,
            bundle_path: Some(PathBuf::from("x")),
            own_row: false,
        }
    }

    fn take(procs: Vec<RawProc>, places: Vec<(i32, Place)>, windows: &[i32]) -> ProcessSnapshot {
        let read = Reading {
            started: Instant::now(),
            procs,
            places: places.into_iter().collect(),
            windows: windows.iter().copied().collect(),
            names: HashMap::from([(2, "blueman-applet".to_owned())]),
        };
        snapshot(read, 100 * MB, 2)
    }

    #[test]
    fn the_system_keeps_what_has_no_row() {
        let read = Footprint::Read(10 * MB);
        let snap = take(
            vec![
                proc_(1, read, "a"),
                proc_(2, read, "a"),
                proc_(3, read, "system part"),
                proc_(4, read, "without a place"),
                proc_(5, Footprint::Unreadable, "refused"),
            ],
            vec![
                (1, Place::App(row("a"))),
                (2, Place::App(row("a"))),
                (3, Place::System),
                // A row, but no figure: never shown as 0.
                (5, Place::App(row("b"))),
            ],
            &[],
        );
        assert_eq!(snap.apps.len(), 1);
        assert_eq!(snap.apps[0].pids, [1, 2]);
        assert_eq!(snap.apps[0].memory_bytes, 20 * MB);
        assert_eq!(snap.apps[0].cpu_pct, 50.0, "of two processors");
        assert_eq!(snap.system_bucket_bytes, 80 * MB);
        assert_eq!((snap.readable_count, snap.unreadable_count), (2, 3));
        assert_eq!(snap.apps[0].processes[0].start_secs, 7);
        assert!(!snap.apps[0].processes[0].via_host);
        let names = |i: usize| snap.apps[0].processes[i].name.as_str();
        assert_eq!((names(0), names(1)), ("a", "blueman-applet"));
    }

    /// AC-7: `main_exe` is what the confirmation promises to ask.
    #[test]
    fn windows_that_can_be_asked() {
        let asked = |row: Row, windows: &[i32]| {
            let procs = vec![proc_(1, Footprint::Read(MB), "a")];
            let snap = take(procs, vec![(1, Place::App(row))], windows);
            snap.apps[0].processes[0].main_exe
        };
        assert!(asked(row("org.x"), &[1]));
        assert!(asked(row(r"exe:c:\x\chrome.exe"), &[1]));
        assert!(asked(row("exe:/usr/bin/mpv"), &[1]));
        assert!(!asked(row("org.x"), &[2]), "another process has it");
        // An entry of a program that runs in Python is an app like any other.
        assert!(asked(row("python3"), &[1]));
        for key in [
            "exe:/usr/bin/python3.12",
            r"exe:c:\python312\pythonw.exe",
            "name:Electron",
            r"exe:c:\program files\nodejs\node.exe",
            "exe:4242:/usr/bin/java",
        ] {
            assert!(!asked(row(key), &[1]), "{key}");
        }
        assert!(!asked(own_row("exe:/x/tool", "tool"), &[1]));
    }

    #[test]
    fn the_cost_is_said_once() {
        let snap = take(vec![proc_(1, Footprint::Unreadable, "a")], vec![], &[]);
        let mut cost = Cost::default();
        for i in 1..COST_SAMPLES as u64 {
            assert_eq!(cost.add(Duration::from_millis(i), &snap), None);
        }
        // 1 to 19 ms and one of 900: the slow one does not move the median.
        assert_eq!(
            cost.add(Duration::from_millis(900), &snap).as_deref(),
            Some("processes: median refresh 11.0 ms, 0 readable, 1 unreadable")
        );
        for _ in 0..2 * COST_SAMPLES {
            assert_eq!(cost.add(Duration::from_millis(5), &snap), None);
        }
    }
}
