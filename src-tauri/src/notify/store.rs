//! IMPURE ledger file (SPEC-0015 §3.4): `notify-state.json` next to
//! `settings.json`, loaded with SPEC-0013's move-aside rule and saved with
//! `atomic_file`.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::ledger::{self, Ledger, LedgerError};

pub const FILE_NAME: &str = "notify-state.json";
/// Where an unreadable file is moved (replacing an older one).
pub const BAD_FILE_NAME: &str = "notify-state.bad.json";

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    Ledger(LedgerError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Ledger(e) => write!(f, "{e}"),
        }
    }
}

/// A missing file is an empty ledger.
pub fn load(path: &Path) -> Result<Ledger, LoadError> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map_err(|e| LedgerError::Json(e.to_string()))
            .and_then(|text| ledger::from_json(&text))
            .map_err(LoadError::Ledger),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Ledger::default()),
        Err(e) => Err(LoadError::Io(e)),
    }
}

/// Atomic (`atomic_file::write_atomic`); pruned at `wall`.
pub fn save(path: &Path, l: &Ledger, wall: u64) -> io::Result<()> {
    crate::atomic_file::write_atomic(path, ledger::to_json(l, wall).as_bytes())
}

/// The setup helper: an unreadable file is moved aside and an empty ledger
/// used; another I/O error means no saving this run (`None` path).
pub fn open(path: Option<PathBuf>) -> (Ledger, Option<PathBuf>) {
    let Some(path) = path else {
        return (Ledger::default(), None);
    };
    match load(&path) {
        Ok(l) => (l, Some(path)),
        Err(LoadError::Ledger(e)) => {
            let bad = path.with_file_name(BAD_FILE_NAME);
            if let Err(rename) = fs::rename(&path, &bad) {
                log::error!("notify: could not move the unreadable state aside: {rename}");
            }
            log::error!("notify: state unreadable ({e}), moved aside");
            (Ledger::default(), Some(path))
        }
        Err(LoadError::Io(e)) => {
            log::error!("notify: state not readable ({e}), not saving this run");
            (Ledger::default(), None)
        }
    }
}
