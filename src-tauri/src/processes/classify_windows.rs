//! PURE: which row a process of Windows goes to (SPEC-0032 §3.5).

use std::collections::HashMap;

use super::place::{Facts, Place};

/// One process with what only Windows knows.
#[allow(dead_code)] // SPEC-0032 reads the processes
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowsProc {
    pub facts: Facts,
    /// `GetApplicationUserModelId`, for the name and the icon of a store app.
    pub app_id: Option<String>,
}

/// The place of each process by pid; a pid that is missing has none yet.
// SPEC-0032 fills this: the rules of §3.5, and the argument that gives names.
#[allow(dead_code)]
pub fn places(_procs: &[WindowsProc], _self_pid: i32) -> HashMap<i32, Place> {
    HashMap::new()
}
