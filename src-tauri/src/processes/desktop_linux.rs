//! PURE parser of desktop entries (SPEC-0032 §3.7), and their index.

use std::path::{Path, PathBuf};

/// One app that the desktop shows.
#[allow(dead_code)] // SPEC-0032 reads the folders
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopEntry {
    pub id: String,
    pub file: PathBuf,
    pub name: String,
    pub icon: Option<String>,
    /// The program of `Exec`, found through `PATH` with links resolved.
    pub program: Option<PathBuf>,
    /// `Exec` has no argument but field codes.
    pub bare: bool,
}

// SPEC-0032 fills this, and adds the index by program and by unit.
#[allow(dead_code)]
pub fn parse(_id: &str, _file: &Path, _text: &str, _langs: &[String]) -> Option<DesktopEntry> {
    None
}
