//! The collectors' error type on Windows and Linux (SPEC-0031 §3.1). The macOS one
//! is in `sysctl`; the module has the same name on every system, so no `use`
//! line differs.

use std::fmt;

/// Why a collector could not read a value. No user data in any variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CollectError {
    /// A system call failed, with the code the system gave.
    Os { call: &'static str, code: i64 },
    /// The answer was not in the expected form.
    Parse { what: &'static str },
}

impl CollectError {
    /// A stable key per error kind, for rate-limited logging (SPEC-0004 §3.10).
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Os { call, .. } => call,
            Self::Parse { what } => what,
        }
    }
}

impl fmt::Display for CollectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Os { call, code } => write!(f, "{call}: code {code}"),
            Self::Parse { what } => write!(f, "unexpected {what}"),
        }
    }
}

impl std::error::Error for CollectError {}

/// A failed Win32 call, with its HRESULT.
#[cfg(target_os = "windows")]
pub fn os(call: &'static str, e: &windows::core::Error) -> CollectError {
    CollectError::Os {
        call,
        code: e.code().0.into(),
    }
}

/// A failed read, with its errno; -1 when the system gave none.
#[cfg(target_os = "linux")]
pub fn io(call: &'static str, e: &std::io::Error) -> CollectError {
    CollectError::Os {
        call,
        code: e.raw_os_error().unwrap_or(-1).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::CollectError;

    #[test]
    fn kinds_and_words() {
        let os = CollectError::Os {
            call: "GetSystemTimes",
            code: -5,
        };
        assert_eq!(
            (os.kind(), os.to_string()),
            ("GetSystemTimes", "GetSystemTimes: code -5".into())
        );
        let parse = CollectError::Parse { what: "meminfo" };
        assert_eq!(
            (parse.kind(), parse.to_string()),
            ("meminfo", "unexpected meminfo".into())
        );
    }
}
