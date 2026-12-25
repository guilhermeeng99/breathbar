//! PURE: parsers of the files of `/proc/<pid>` (SPEC-0032 §3.4). Text that
//! does not have the known form gives `None`.

/// What `stat` says.
#[allow(dead_code)] // SPEC-0032 reads the files
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat {
    /// Cut to 15 characters by the system.
    pub name: String,
    pub state: char,
    pub ppid: i32,
    /// User plus system time, in clock ticks.
    pub cpu_ticks: u64,
    /// Field 22, in clock ticks since the computer started.
    pub start: u64,
}

// SPEC-0032 fills this.
#[allow(dead_code)]
pub fn stat(_text: &str) -> Option<Stat> {
    None
}

/// `statm`: resident minus shared pages.
// SPEC-0032 fills this.
#[allow(dead_code)]
pub fn private_pages(_text: &str) -> Option<u64> {
    None
}

/// `status`: the first number of `Uid:`.
// SPEC-0032 fills this.
#[allow(dead_code)]
pub fn uid(_text: &str) -> Option<u32> {
    None
}

/// `cgroup`: the last part of the path.
// SPEC-0032 fills this.
#[allow(dead_code)]
pub fn unit(_text: &str) -> Option<String> {
    None
}
