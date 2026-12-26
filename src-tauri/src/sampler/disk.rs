//! Disk: real free space (`statfs`) and Finder's "available" (`NSURL` keys)
//! (SPEC-0004 §3.5). Two reads, two cadences.

use std::path::PathBuf;

#[cfg(target_os = "macos")]
use objc2_foundation::{NSArray, NSNumber, NSString, NSURL};

use super::DiskSample;
#[cfg(target_os = "macos")]
use super::sysctl::{CollectError, last_errno};

/// The data volume: where user files live and what `df` reports.
#[cfg(target_os = "macos")]
const DATA_VOLUME: &std::ffi::CStr = c"/System/Volumes/Data";

/// One disk read's result.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskUpdate {
    RealFree(u64),
    Available { capacity: u64, available: u64 },
}

/// What has been read so far. A `DiskSample` exists only once both reads
/// have succeeded; afterwards each read updates its own fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiskParts {
    real_free: Option<u64>,
    capacity_available: Option<(u64, u64)>,
}

impl DiskParts {
    pub fn sample(&self) -> Option<DiskSample> {
        let real_free = self.real_free?;
        let (capacity, available) = self.capacity_available?;
        Some(DiskSample {
            capacity,
            available,
            real_free,
        })
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn merge(prev: DiskParts, update: DiskUpdate) -> DiskParts {
    match update {
        DiskUpdate::RealFree(v) => DiskParts {
            real_free: Some(v),
            ..prev
        },
        DiskUpdate::Available {
            capacity,
            available,
        } => DiskParts {
            capacity_available: Some((capacity, available)),
            ..prev
        },
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn real_free(bavail: u64, bsize: u64) -> u64 {
    bavail.saturating_mul(bsize)
}

/// Off macOS one read answers for the whole sample, and nothing can be freed
/// on demand: "available" and "really free" are the same (SPEC-0031 §3.6).
#[cfg(not(target_os = "macos"))]
pub fn one_volume((capacity, available): (u64, u64)) -> DiskParts {
    DiskParts {
        real_free: Some(available),
        capacity_available: Some((capacity, available)),
    }
}

/// `statfs("/System/Volumes/Data")`: microseconds.
#[cfg(target_os = "macos")]
pub fn read_real_free() -> Result<u64, CollectError> {
    let mut st = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: the path is NUL-terminated and `st` is a writable statfs.
    let rc = unsafe { libc::statfs(DATA_VOLUME.as_ptr(), st.as_mut_ptr()) };
    if rc != 0 {
        return Err(CollectError::Statfs {
            errno: last_errno(),
        });
    }
    // SAFETY: statfs returned 0, so it filled the struct.
    let st = unsafe { st.assume_init() };
    Ok(real_free(st.f_bavail, u64::from(st.f_bsize)))
}

/// Capacity and Finder's "available" for "/" (~10 ms). A new `NSURL` every
/// call: an `NSURL` caches resource values for its lifetime. The caller
/// provides the autorelease pool (the worker wraps every tick in one).
#[cfg(target_os = "macos")]
pub fn read_available() -> Result<(u64, u64), CollectError> {
    let url = NSURL::fileURLWithPath(&NSString::from_str("/"));
    // SAFETY: extern statics provided by Foundation, valid for the process.
    let available_key =
        unsafe { objc2_foundation::NSURLVolumeAvailableCapacityForImportantUsageKey };
    // SAFETY: as above.
    let capacity_key = unsafe { objc2_foundation::NSURLVolumeTotalCapacityKey };
    let keys = NSArray::from_slice(&[available_key, capacity_key]);
    let values = url
        .resourceValuesForKeys_error(&keys)
        .map_err(|e| CollectError::Foundation(format!("resource values: code {}", e.code())))?;
    let number = |key, what: &'static str| -> Result<u64, CollectError> {
        let value = values
            .objectForKey(key)
            .ok_or_else(|| CollectError::Foundation(format!("{what} missing")))?;
        let number = value
            .downcast::<NSNumber>()
            .map_err(|_| CollectError::Foundation(format!("{what} is not a number")))?;
        u64::try_from(number.longLongValue())
            .map_err(|_| CollectError::Foundation(format!("{what} is negative")))
    };
    let capacity = number(capacity_key, "capacity")?;
    let available = number(available_key, "available")?;
    Ok((capacity, available))
}

/// One decimal gigabyte, the unit of `BREATHBAR_FAKE_DISK`.
#[cfg_attr(not(debug_assertions), allow(dead_code))] // release: compiled out of setup
pub const GB: u64 = 1_000_000_000;

/// `BREATHBAR_FAKE_DISK=<capacity>:<available>:<real_free>` in decimal GB
/// (SPEC-0012 §3.10, debug builds only). `None` for anything malformed or
/// impossible (`available` or `real_free` above `capacity`).
#[cfg_attr(not(debug_assertions), allow(dead_code))] // release: compiled out of setup
pub fn parse_fake_disk(s: &str) -> Option<DiskSample> {
    let mut parts = s.trim().split(':');
    let mut next = || -> Option<u64> { parts.next()?.trim().parse::<u64>().ok()?.checked_mul(GB) };
    let (capacity, available, real_free) = (next()?, next()?, next()?);
    if parts.next().is_some() || available > capacity || real_free > capacity {
        return None;
    }
    Some(DiskSample {
        capacity,
        available,
        real_free,
    })
}

/// The forecast history path (SPEC-0012 §3.10): an explicit
/// `BREATHBAR_DISK_HISTORY` wins; else no persistence while the disk override
/// is active (fake points never reach the real file); else the default.
#[cfg_attr(not(debug_assertions), allow(dead_code))] // release: compiled out of setup
pub fn history_path_for(
    fake_disk_active: bool,
    disk_history_env: Option<PathBuf>,
    default: Option<PathBuf>,
) -> Option<PathBuf> {
    match (disk_history_env, fake_disk_active) {
        (Some(env), _) => Some(env),
        (None, true) => None,
        (None, false) => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_disk_parses() {
        assert_eq!(
            parse_fake_disk("494:12:3"),
            Some(DiskSample {
                capacity: 494 * GB,
                available: 12 * GB,
                real_free: 3 * GB,
            })
        );
        // real_free may exceed available (APFS); only capacity bounds both.
        assert!(parse_fake_disk("494:12:13").is_some());
    }

    #[test]
    fn fake_disk_rejects_bad_values() {
        for bad in [
            "",
            "494",
            "494:12",
            "494:12:",
            "494:x:3",
            "494:-1:3",
            "494:12:3:1",
            "100:200:3",
            "100:20:300",
        ] {
            assert_eq!(parse_fake_disk(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn history_path_rules() {
        let env = Some(PathBuf::from("/tmp/env.json"));
        let default = Some(PathBuf::from("/data/disk-history.json"));
        assert_eq!(history_path_for(true, None, default.clone()), None);
        assert_eq!(history_path_for(true, env.clone(), default.clone()), env);
        // Not active, which includes an invalid override value.
        assert_eq!(history_path_for(false, None, default.clone()), default);
        assert_eq!(history_path_for(false, env.clone(), default), env);
    }

    #[test]
    fn real_free_saturates() {
        assert_eq!(real_free(10, 4096), 40960);
        assert_eq!(real_free(u64::MAX, 4096), u64::MAX);
    }

    #[test]
    fn merge_waits_for_both_reads() {
        let p = merge(DiskParts::default(), DiskUpdate::RealFree(5));
        assert_eq!(p.sample(), None);
        let p = merge(
            p,
            DiskUpdate::Available {
                capacity: 100,
                available: 7,
            },
        );
        assert_eq!(
            p.sample(),
            Some(DiskSample {
                capacity: 100,
                available: 7,
                real_free: 5
            })
        );
        let p2 = merge(p, DiskUpdate::RealFree(6));
        assert_eq!(p2.sample().unwrap().real_free, 6);
        assert_eq!(p2.sample().unwrap().available, 7, "carried");
        let p3 = merge(
            p2,
            DiskUpdate::Available {
                capacity: 100,
                available: 9,
            },
        );
        assert_eq!(p3.sample().unwrap().real_free, 6, "carried");
        assert_eq!(p3.sample().unwrap().available, 9);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn one_volume_fills_the_sample() {
        let s = one_volume((100, 40)).sample().unwrap();
        assert_eq!((s.capacity, s.available, s.real_free), (100, 40, 40));
    }

    #[test]
    fn available_alone_is_not_a_sample() {
        let p = merge(
            DiskParts::default(),
            DiskUpdate::Available {
                capacity: 1,
                available: 1,
            },
        );
        assert_eq!(p.sample(), None);
    }
}
