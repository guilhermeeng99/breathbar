//! PURE: which row a process of Linux goes to (SPEC-0032 §3.5).

use std::collections::HashMap;

use super::place::{Facts, Place};

/// One process with what only Linux knows.
#[allow(dead_code)] // SPEC-0032 reads the processes
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinuxProc {
    pub facts: Facts,
    /// The last part of its cgroup path (§3.7).
    pub unit: Option<String>,
}

/// The place of each process by pid; a pid that is missing has none yet.
// SPEC-0032 fills this: the rules of §3.5, and the argument that gives names.
#[allow(dead_code)]
pub fn places(_procs: &[LinuxProc], _self_pid: i32) -> HashMap<i32, Place> {
    HashMap::new()
}
