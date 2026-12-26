//! PURE except `of` and `real_home`: the folders that the places of the scan
//! are below, on Windows and Linux (SPEC-0034 §3.5).

use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Separators, case rule and folder layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // one of them on each system
pub enum Style {
    Windows,
    Linux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(dead_code)] // SPEC-0034 names them in the catalogs
pub enum Base {
    Home,
    Cache,
    Data,
    Local,
    Roaming,
    ProgramData,
    /// `C:\` or `/var`.
    System,
    Downloads,
}

/// Where each base is on this computer. A base that is missing here gives no
/// row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bases {
    pub style: Style,
    pub home: PathBuf,
    pub cache: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub local: Option<PathBuf>,
    pub roaming: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    pub system: Option<PathBuf>,
    pub downloads: Option<PathBuf>,
    /// Never read: the user's own documents and cloud folders.
    pub never: Vec<PathBuf>,
}

impl Bases {
    /// The bases of the real home, found once per run; for another home, its
    /// default folders.
    // SPEC-0034 fills this.
    #[allow(dead_code)]
    pub fn of(home: &Path) -> Cow<'static, Bases> {
        let style = if cfg!(target_os = "windows") {
            Style::Windows
        } else {
            Style::Linux
        };
        Cow::Owned(Self::layout(style, home))
    }

    /// The default folders below `home`, for fixtures and tests.
    // SPEC-0034 fills this. Until then only the home is known.
    #[allow(dead_code)]
    pub fn layout(style: Style, home: &Path) -> Bases {
        Bases {
            style,
            home: home.to_path_buf(),
            cache: None,
            data: None,
            local: None,
            roaming: None,
            program_data: None,
            system: None,
            downloads: None,
            never: Vec::new(),
        }
    }

    /// `rel` uses `/` on both systems. `None` for a base that is missing here.
    // SPEC-0034 fills this.
    #[allow(dead_code)]
    pub fn join(&self, _base: Base, _rel: &str) -> Option<PathBuf> {
        None
    }

    /// The folder of a WSL disk, if it is where WSL itself puts one.
    // SPEC-0034 fills this.
    #[allow(dead_code)]
    pub fn wsl_disk(&self, _base_path: &str) -> Option<PathBuf> {
        None
    }
}

/// The real home, canonical and without `\\?\`. `None`: nothing is scanned.
// SPEC-0034 fills this.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn real_home() -> Option<PathBuf> {
    None
}
