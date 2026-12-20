//! Typed `sysctlbyname` and the collectors' error type (SPEC-0004 §3.4).

use std::ffi::CStr;
use std::fmt;
use std::mem::{MaybeUninit, size_of};

/// Why a collector could not read a value. No user data in any variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CollectError {
    Sysctl {
        name: String,
        errno: i32,
    },
    SysctlSize {
        name: String,
        expected: usize,
        got: usize,
    },
    Mach {
        call: &'static str,
        kr: i32,
    },
    Statfs {
        errno: i32,
    },
    Foundation(String),
    Unexpected {
        what: &'static str,
        value: i64,
    },
}

impl CollectError {
    /// A stable key per error kind, for rate-limited logging (§3.10).
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Sysctl { .. } => "sysctl",
            Self::SysctlSize { .. } => "sysctl_size",
            Self::Mach { .. } => "mach",
            Self::Statfs { .. } => "statfs",
            Self::Foundation(_) => "foundation",
            Self::Unexpected { what, .. } => what,
        }
    }
}

impl fmt::Display for CollectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sysctl { name, errno } => write!(f, "sysctl {name}: errno {errno}"),
            Self::SysctlSize {
                name,
                expected,
                got,
            } => write!(f, "sysctl {name}: expected {expected} bytes, got {got}"),
            Self::Mach { call, kr } => write!(f, "{call}: kern_return {kr}"),
            Self::Statfs { errno } => write!(f, "statfs: errno {errno}"),
            Self::Foundation(what) => write!(f, "foundation: {what}"),
            Self::Unexpected { what, value } => write!(f, "unexpected {what}: {value}"),
        }
    }
}

impl std::error::Error for CollectError {}

/// Plain C data that is valid for every bit pattern the kernel may write.
/// Sealed: only the types the collectors read implement it.
pub trait Plain: Copy + private::Sealed {}

mod private {
    pub trait Sealed {}
}

macro_rules! plain {
    ($($t:ty),*) => {$(
        impl private::Sealed for $t {}
        impl Plain for $t {}
    )*};
}
plain!(i32, u32, u64, libc::xsw_usage, libc::timeval);

pub(crate) fn last_errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// Reads a fixed-size sysctl. Fails if the kernel returns a different size,
/// so a type mistake is an error, not garbage. The buffer is twice the size of
/// `T`: with an exact-size buffer the kernel silently down-converts some values.
pub fn read<T: Plain>(name: &CStr) -> Result<T, CollectError> {
    let mut buf = MaybeUninit::<[T; 2]>::uninit();
    let mut len = 2 * size_of::<T>();
    // SAFETY: `name` is NUL-terminated; `buf` is writable for `len` bytes; no new
    // value is set (null pointer, length 0).
    let rc = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return Err(CollectError::Sysctl {
            name: name.to_string_lossy().into_owned(),
            errno: last_errno(),
        });
    }
    if len != size_of::<T>() {
        return Err(CollectError::SysctlSize {
            name: name.to_string_lossy().into_owned(),
            expected: size_of::<T>(),
            got: len,
        });
    }
    // SAFETY: the kernel wrote exactly size_of::<T>() bytes at the start of the
    // buffer, and `T: Plain` is valid for any bit pattern.
    Ok(unsafe { buf.as_ptr().cast::<T>().read() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagesize_as_u32_is_a_size_error() {
        let err = read::<u32>(c"hw.pagesize").unwrap_err();
        assert_eq!(
            err,
            CollectError::SysctlSize {
                name: "hw.pagesize".into(),
                expected: 4,
                got: 8
            }
        );
    }

    #[test]
    fn memsize_as_u32_is_a_size_error() {
        assert!(matches!(
            read::<u32>(c"hw.memsize"),
            Err(CollectError::SysctlSize { .. })
        ));
    }

    #[test]
    fn pagesize_as_u64_reads() {
        let page = read::<u64>(c"hw.pagesize").unwrap();
        assert!(page == 4096 || page == 16384, "page {page}");
    }

    #[test]
    fn unknown_name_is_a_sysctl_error() {
        assert!(matches!(
            read::<u32>(c"breathbar.nope"),
            Err(CollectError::Sysctl { .. })
        ));
    }
}
