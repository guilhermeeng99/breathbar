//! Disk: real free space (`statfs`) and Finder's "available" (`NSURL` keys)
//! (SPEC-0004 §3.5). Two reads, two cadences.

use objc2_foundation::{NSArray, NSNumber, NSString, NSURL};

use super::DiskSample;
use super::sysctl::{CollectError, last_errno};

/// The data volume: where user files live and what `df` reports.
const DATA_VOLUME: &std::ffi::CStr = c"/System/Volumes/Data";

/// One disk read's result.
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

pub fn real_free(bavail: u64, bsize: u64) -> u64 {
    bavail.saturating_mul(bsize)
}

/// `statfs("/System/Volumes/Data")`: microseconds.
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

#[cfg(test)]
mod tests {
    use super::*;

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
