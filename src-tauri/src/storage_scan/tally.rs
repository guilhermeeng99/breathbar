//! Aggregation rules (SPEC-0018 §3.5), pure: allocated bytes, hard links once
//! per scan (first category wins), and the entry rules: symlinks ignored, mount
//! points and triggers never descended, other devices ignored, dataless
//! directories never descended.

use std::collections::HashSet;

use super::parse::{DIR_MNTSTATUS_TRIGGER, Entry, Kind, SF_DATALESS};

/// The hard-link set holds at most this many `(dev, ino)` pairs (§3.7).
pub const LINK_CAP: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Descend {
    Yes,
    No,
}

/// Per-category sums.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sums {
    pub bytes: u64,
    pub unreadable_dirs: u32,
    pub entries: u64,
    /// The hard-link set was full: some multi-link files may count twice.
    pub link_overflow: bool,
}

#[derive(Debug)]
pub struct Tally {
    links: HashSet<(u32, u64)>,
    link_cap: usize,
    /// Mount points and triggers met (logged as a count).
    pub mounts_skipped: u32,
}

impl Tally {
    pub fn new(link_cap: usize) -> Self {
        Self {
            links: HashSet::new(),
            link_cap,
            mounts_skipped: 0,
        }
    }

    /// Counts `e` into `sums`; says whether a directory should be descended.
    pub fn add(&mut self, e: &Entry, root_dev: u32, sums: &mut Sums) -> Descend {
        sums.entries += 1;
        if e.error != 0 {
            if e.kind == Kind::Dir {
                sums.unreadable_dirs += 1;
            }
            return Descend::No;
        }
        match e.kind {
            Kind::Symlink | Kind::Other => return Descend::No,
            Kind::Dir | Kind::File => {}
        }
        let mask = libc::DIR_MNTSTATUS_MNTPOINT | DIR_MNTSTATUS_TRIGGER;
        if e.kind == Kind::Dir && e.mount_status & mask != 0 {
            self.mounts_skipped += 1;
            return Descend::No;
        }
        if e.dev != root_dev {
            return Descend::No;
        }
        if e.kind == Kind::Dir {
            return if e.flags & SF_DATALESS != 0 {
                Descend::No
            } else {
                Descend::Yes
            };
        }
        if e.links > 1 {
            if self.links.contains(&(e.dev, e.ino)) {
                return Descend::No;
            }
            if self.links.len() < self.link_cap {
                self.links.insert((e.dev, e.ino));
            } else {
                sums.link_overflow = true;
            }
        }
        sums.bytes = sums.bytes.saturating_add(e.alloc);
        Descend::No
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(kind: Kind) -> Entry<'static> {
        Entry {
            name: c"x",
            kind,
            dev: 7,
            ino: 1,
            flags: 0,
            mount_status: 0,
            links: 1,
            alloc: 4096,
            error: 0,
        }
    }

    #[test]
    fn hard_link_counts_once_across_categories() {
        let mut t = Tally::new(LINK_CAP);
        let link = Entry {
            links: 2,
            ino: 9,
            ..e(Kind::File)
        };
        let (mut a, mut b) = (Sums::default(), Sums::default());
        t.add(&link, 7, &mut a);
        t.add(&link, 7, &mut a);
        t.add(&link, 7, &mut b);
        assert_eq!((a.bytes, b.bytes), (4096, 0));
        // Single-link files with equal inode numbers are not deduplicated.
        t.add(&e(Kind::File), 7, &mut b);
        t.add(&e(Kind::File), 7, &mut b);
        assert_eq!(b.bytes, 8192);
    }

    #[test]
    fn link_set_full_counts_without_dedup() {
        let mut t = Tally::new(1);
        let mut s = Sums::default();
        t.add(
            &Entry {
                links: 2,
                ino: 1,
                ..e(Kind::File)
            },
            7,
            &mut s,
        );
        t.add(
            &Entry {
                links: 2,
                ino: 2,
                ..e(Kind::File)
            },
            7,
            &mut s,
        );
        t.add(
            &Entry {
                links: 2,
                ino: 2,
                ..e(Kind::File)
            },
            7,
            &mut s,
        );
        assert_eq!(s.bytes, 3 * 4096);
        assert!(s.link_overflow);
    }

    #[test]
    fn symlinks_and_others_ignored() {
        let mut t = Tally::new(LINK_CAP);
        let mut s = Sums::default();
        assert_eq!(t.add(&e(Kind::Symlink), 7, &mut s), Descend::No);
        assert_eq!(t.add(&e(Kind::Other), 7, &mut s), Descend::No);
        assert_eq!((s.bytes, s.entries), (0, 2));
    }

    #[test]
    fn mount_points_and_triggers_on_the_same_device_not_descended() {
        let mut t = Tally::new(LINK_CAP);
        let mut s = Sums::default();
        for status in [libc::DIR_MNTSTATUS_MNTPOINT, DIR_MNTSTATUS_TRIGGER] {
            let d = Entry {
                mount_status: status,
                ..e(Kind::Dir)
            };
            assert_eq!(t.add(&d, 7, &mut s), Descend::No);
        }
        assert_eq!((s.unreadable_dirs, t.mounts_skipped), (0, 2));
    }

    #[test]
    fn other_device_ignored() {
        let mut t = Tally::new(LINK_CAP);
        let mut s = Sums::default();
        assert_eq!(
            t.add(
                &Entry {
                    dev: 8,
                    ..e(Kind::Dir)
                },
                7,
                &mut s
            ),
            Descend::No
        );
        assert_eq!(
            t.add(
                &Entry {
                    dev: 8,
                    ..e(Kind::File)
                },
                7,
                &mut s
            ),
            Descend::No
        );
        assert_eq!(s.bytes, 0);
        assert_eq!(t.add(&e(Kind::Dir), 7, &mut s), Descend::Yes);
    }

    #[test]
    fn dataless_dirs_not_descended() {
        let mut t = Tally::new(LINK_CAP);
        let mut s = Sums::default();
        let d = Entry {
            flags: SF_DATALESS,
            ..e(Kind::Dir)
        };
        assert_eq!(t.add(&d, 7, &mut s), Descend::No);
    }

    #[test]
    fn allocated_bytes_and_errors() {
        let mut t = Tally::new(LINK_CAP);
        let mut s = Sums::default();
        t.add(
            &Entry {
                alloc: 12_288,
                ..e(Kind::File)
            },
            7,
            &mut s,
        );
        t.add(
            &Entry {
                error: 13,
                ..e(Kind::Dir)
            },
            7,
            &mut s,
        );
        t.add(
            &Entry {
                error: 13,
                ..e(Kind::File)
            },
            7,
            &mut s,
        );
        assert_eq!((s.bytes, s.unreadable_dirs), (12_288, 1));
    }
}
