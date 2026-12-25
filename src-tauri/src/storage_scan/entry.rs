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
// A listing of Windows has no other kind.
#[cfg_attr(target_os = "windows", allow(dead_code))]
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

#[cfg(any(test, not(target_os = "macos")))]
impl Entry<'_> {
    /// A folder of this volume whose content is here: no link, no mount, and not
    /// in the cloud.
    pub fn is_real_folder(&self) -> bool {
        self.kind == Kind::Dir
            && self.error == 0
            && self.mount_status == 0
            && self.flags & DATALESS == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use crate::storage_scan::parse::{DIR_MNTSTATUS_TRIGGER, SF_DATALESS};

    #[test]
    fn links_mounts_and_cloud_folders_are_not_real() {
        let folder = Entry {
            name: c"x",
            kind: Kind::Dir,
            dev: 1,
            ino: 1,
            flags: 0,
            mount_status: 0,
            links: 1,
            alloc: 0,
            error: 0,
        };
        assert!(folder.is_real_folder());
        for other in [
            Entry {
                kind: Kind::Symlink,
                ..folder
            },
            Entry {
                kind: Kind::File,
                ..folder
            },
            Entry {
                flags: DATALESS,
                ..folder
            },
            Entry {
                mount_status: MOUNT_POINT,
                ..folder
            },
            Entry {
                mount_status: TRIGGER,
                ..folder
            },
            Entry { error: 1, ..folder },
        ] {
            assert!(!other.is_real_folder(), "{other:?}");
        }
    }

    /// macOS: the reader copies the kernel's values as they are.
    #[cfg(target_os = "macos")]
    #[test]
    fn constants_match_the_system() {
        assert_eq!(MOUNT_POINT, libc::DIR_MNTSTATUS_MNTPOINT);
        assert_eq!(TRIGGER, DIR_MNTSTATUS_TRIGGER);
        assert_eq!(DATALESS, SF_DATALESS);
    }
}
