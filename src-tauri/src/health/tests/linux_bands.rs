//! SPEC-0031 AC-5: the storage bands of Linux, in GB as the health model has them.
//! The other systems have `thermal_storage`.

use super::*;
use crate::health::StorageLevel::{self, Critical, Low, Ok};
use crate::health::rules::storage_next;

/// A read of Linux: "actually free" is always the available space.
fn free(bytes: u64) -> DiskSample {
    disk(bytes, bytes)
}

#[test]
fn bands_enter_and_leave() {
    for (from, available, to) in [
        (Ok, 10 * GB, Ok),
        (Ok, 10 * GB - 1, Low),
        (Low, 12 * GB - 1, Low),
        (Low, 12 * GB, Ok),
        (Low, 3 * GB, Low),
        (Low, 3 * GB - 1, Critical),
        (Ok, 3 * GB - 1, Critical),
        (Critical, 5 * GB - 1, Critical),
        (Critical, 5 * GB, Low),
        (Critical, 12 * GB, Ok),
    ] {
        let next = storage_next(from, Some(&free(available)));
        assert_eq!(next, to, "{from:?} {available}");
    }
    // The third pair exists for the shared rule; no read of Linux reaches it alone.
    for (from, real_free, to) in [
        (Ok, GB, Ok),
        (Ok, GB - 1, Critical),
        (Critical, 2 * GB - 1, Critical),
        (Critical, 2 * GB, Ok),
    ] {
        let next = storage_next(from, Some(&disk(100 * GB, real_free)));
        assert_eq!(next, to, "{from:?} {real_free}");
    }
}

#[test]
fn a_full_disk_is_never_called_actually_free() {
    let mut s = Stream::new();
    let mut step = |secs, available| {
        s.sample.disk = Some(free(available));
        let r = s.at(secs).clone();
        let real = r.reasons.iter().any(|x| x.by_real_free);
        (r.dims.storage.level, kinds(&r), real)
    };
    let none: Vec<&str> = Vec::new();
    assert_eq!(step(0, 20 * GB), (StorageLevel::Ok, none, false));
    assert_eq!(step(5, 9 * GB), (Low, vec!["DiskLow"], false));
    assert_eq!(step(10, 2 * GB), (Critical, vec!["DiskFull"], false));
    assert_eq!(step(15, GB / 2), (Critical, vec!["DiskFull"], false));
}
