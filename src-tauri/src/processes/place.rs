//! PURE: what a refresh learns about one process off macOS and where the
//! process goes (SPEC-0032 §3.2). The rules are in `classify_windows.rs` and
//! `classify_linux.rs`.

use super::aggregate::Row;

/// The facts that both systems have. `classify_windows` adds the app id,
/// `classify_linux` the unit.
#[allow(dead_code)] // SPEC-0032 reads the processes and applies the rules
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub pid: i32,
    pub ppid: Option<i32>,
    /// The system's own start value, only compared for equality.
    pub start: u64,
    /// This user's process, one that Breathbar may read and end.
    pub ours: bool,
    /// It has a window that can be asked to close (§3.6).
    pub window: bool,
    pub name: String,
    pub path: Option<String>,
}

/// Where a process goes.
#[allow(dead_code)] // SPEC-0032 applies the rules
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Counted in the system row: its memory is never read as an app's.
    System,
    App(Row),
}

// SPEC-0032 fills this: the walk up the parents, in order of `(start, pid)`.
