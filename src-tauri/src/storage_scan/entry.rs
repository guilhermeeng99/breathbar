//! One directory entry as the scanner sees it (SPEC-0018 §3.5). The reader of
//! the system fills it: on macOS `parse`, from a `getattrlistbulk` buffer.

use std::ffi::CStr;

/// `Entry.mount_status`: something is mounted there.
pub const MOUNT_POINT: u32 = 0x1;
/// `Entry.mount_status`: opening it would mount something.
pub const TRIGGER: u32 = 0x2;
/// `Entry.flags`: the content is not on this disk.
pub const DATALESS: u32 = 0x4000_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// SPEC-0034 answers the other kinds off macOS.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Kind {
    File,
    Dir,
    Symlink,
    /// Sockets, fifos, devices; also an entry without a returned type.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub name: &'a CStr,
    pub kind: Kind,
    pub dev: u32,
    pub ino: u64,
    pub flags: u32,
    pub mount_status: u32,
    pub links: u32,
    pub alloc: u64,
    pub error: u32,
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::storage_scan::parse::{DIR_MNTSTATUS_TRIGGER, SF_DATALESS};

    /// macOS: the reader copies the kernel's values as they are.
    #[test]
    fn constants_match_the_system() {
        assert_eq!(MOUNT_POINT, libc::DIR_MNTSTATUS_MNTPOINT);
        assert_eq!(TRIGGER, DIR_MNTSTATUS_TRIGGER);
        assert_eq!(DATALESS, SF_DATALESS);
    }
}
