//! PURE except `of` and `real_home`: the folders that the places of the scan
//! are below, on Windows and Linux (SPEC-0034 §3.5). Paths are compared as text,
//! by the rules of a [`Style`], so both systems are tested everywhere.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "macos"))]
use std::sync::OnceLock;

/// Asks the system once per run: this touches the disk.
#[cfg(not(target_os = "macos"))]
#[cfg_attr(target_os = "windows", path = "bases_windows.rs")]
#[cfg_attr(target_os = "linux", path = "bases_linux.rs")]
mod system;

/// For everybody who needs a folder of the user on Windows: it never waits for a
/// server.
#[cfg(target_os = "windows")]
pub use system::known;

/// Separators, case rule and folder layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Windows,
    Linux,
}

impl Style {
    pub const HOST: Self = if cfg!(target_os = "windows") {
        Self::Windows
    } else {
        Self::Linux
    };

    fn is_separator(self, byte: u8) -> bool {
        byte == b'/' || (self == Self::Windows && byte == b'\\')
    }

    /// The parts between separators. ASCII bytes mean the same in every
    /// encoding that `as_encoded_bytes` may give.
    pub fn parts(self, path: &Path) -> impl Iterator<Item = &[u8]> {
        path.as_os_str()
            .as_encoded_bytes()
            .split(move |b| self.is_separator(*b))
            .filter(|part| !part.is_empty())
    }

    /// Windows does not tell `DESKTOP` from `Desktop`; Linux does.
    fn same(self, a: &[u8], b: &[u8]) -> bool {
        match self {
            Self::Windows => a.eq_ignore_ascii_case(b),
            Self::Linux => a == b,
        }
    }

    /// Absolute (`X:\…` on Windows, never `\\server` or `\\?\`) and without a
    /// `.` or `..` part, so the text names what the system will open. A second
    /// `:` on Windows would name a stream, another way to write a folder.
    pub fn is_clean(self, path: &Path) -> bool {
        let bytes = path.as_os_str().as_encoded_bytes();
        let absolute = match self {
            Self::Windows => {
                matches!(bytes, [drive, b':', sep, rest @ ..]
                    if drive.is_ascii_alphabetic()
                        && self.is_separator(*sep)
                        && !rest.contains(&b':'))
            }
            Self::Linux => bytes.first() == Some(&b'/'),
        };
        absolute && !self.parts(path).any(|p| p == b"." || p == b"..")
    }

    /// The parts of `path` after `base`; `None` when it is not inside. A folder
    /// is inside itself.
    pub fn below<'a>(self, path: &'a Path, base: &Path) -> Option<impl Iterator<Item = &'a [u8]>> {
        let mut rest = self.parts(path);
        for want in self.parts(base) {
            if !rest.next().is_some_and(|part| self.same(part, want)) {
                return None;
            }
        }
        Some(rest)
    }

    pub fn is_below(self, path: &Path, base: &Path) -> bool {
        self.below(path, base).is_some()
    }

    /// Whether `folder` can be closed with all that is in it: it is a path, and it
    /// does not hold the home.
    pub fn can_close(self, folder: &Path, home: &Path) -> bool {
        self.is_clean(folder) && !self.is_below(home, folder)
    }

    /// `root` with the parts of `rel` (which uses `/`) after it.
    pub fn join(self, root: &Path, rel: &str) -> PathBuf {
        let mut text = root.as_os_str().to_owned();
        for part in rel.split('/').filter(|p| !p.is_empty()) {
            let last = text.as_encoded_bytes().last().copied();
            if !last.is_some_and(|b| self.is_separator(b)) {
                text.push(match self {
                    Self::Windows => "\\",
                    Self::Linux => "/",
                });
            }
            text.push(part);
        }
        text.into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Base {
    Home,
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    Cache,
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    Data,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Local,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Roaming,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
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

#[cfg(not(target_os = "macos"))]
static REAL: OnceLock<Option<Bases>> = OnceLock::new();

/// The real home, canonical and without `\\?\`. `None`: nothing is scanned. The
/// first call asks the disk, so it is not for the main thread; the scanner makes
/// it before anyone else knows the home.
#[cfg(not(target_os = "macos"))]
pub fn real_home() -> Option<PathBuf> {
    let bases = REAL.get_or_init(|| {
        let found = system::find();
        if found.is_none() {
            log::warn!("scan: no user folder on the drive of the system, so no scan");
        }
        found
    });
    bases.as_ref().map(|b| b.home.clone())
}

impl Bases {
    /// The bases of the real home; for another home (a fixture tree) its default
    /// folders, and none outside it, so that such a scan never reads the
    /// computer's own system folders.
    pub fn of(home: &Path) -> Cow<'static, Bases> {
        #[cfg(not(target_os = "macos"))]
        if let Some(Some(real)) = REAL.get()
            && real.home == home
        {
            return Cow::Borrowed(real);
        }
        Cow::Owned(Bases {
            program_data: None,
            system: None,
            ..Self::layout(Style::HOST, home)
        })
    }

    /// The default folders of `home`, for fixtures and tests.
    pub fn layout(style: Style, home: &Path) -> Bases {
        let below = |rel: &str| Some(style.join(home, rel));
        let empty = Bases {
            style,
            home: home.to_path_buf(),
            cache: None,
            data: None,
            local: None,
            roaming: None,
            program_data: None,
            system: None,
            downloads: below("Downloads"),
            never: ["Desktop", "Documents", "Pictures", "Music", "Videos"]
                .iter()
                .map(|name| style.join(home, name))
                .collect(),
        };
        match style {
            Style::Windows => {
                let mut never = empty.never.clone();
                never.push(style.join(home, "OneDrive"));
                Bases {
                    local: below("AppData/Local"),
                    roaming: below("AppData/Roaming"),
                    program_data: Some("C:\\ProgramData".into()),
                    system: Some("C:\\".into()),
                    never,
                    ..empty
                }
            }
            Style::Linux => {
                let mut never = empty.never.clone();
                never.extend(["Public", "Templates"].map(|name| style.join(home, name)));
                Bases {
                    cache: below(".cache"),
                    data: below(".local/share"),
                    system: Some("/var".into()),
                    never,
                    ..empty
                }
            }
        }
    }

    /// `name` is what the system calls Downloads, `real` is where that leads. When
    /// nobody can say where, its switch guards nothing, so the name is closed like
    /// the user's other folders.
    pub fn with_downloads(mut self, name: PathBuf, real: Option<PathBuf>) -> Bases {
        if real.is_none() {
            self.never.push(name);
        }
        self.downloads = real;
        self
    }

    /// The rules of §3.5 about folders that the user or the system may have put
    /// anywhere. `None` when there is no home that can be scanned.
    pub fn checked(mut self) -> Option<Bases> {
        let style = self.style;
        if !style.is_clean(&self.home) {
            return None;
        }
        // `C:\` and `/` are no home: everything would be below them. The drive
        // is itself a part.
        let root_parts = usize::from(style == Style::Windows);
        if style.parts(&self.home).count() <= root_parts {
            return None;
        }
        let home = self.home.clone();
        // A base that is the home, or holds it, would open every folder there.
        let holds_home = |p: &Path| style.is_below(&home, p);
        let inside = |p: &Path| style.is_below(p, &home) && !holds_home(p);
        let on_drive = |p: &Path| same_drive(p, &home) && !holds_home(p);
        let usable = |p: &PathBuf| {
            style.is_clean(p)
                && match style {
                    Style::Windows => on_drive(p),
                    Style::Linux => inside(p),
                }
        };
        for base in [
            &mut self.cache,
            &mut self.data,
            &mut self.local,
            &mut self.roaming,
            &mut self.program_data,
            &mut self.downloads,
        ] {
            *base = base.take().filter(usable);
        }
        self.never
            .extend(["Desktop", "Documents"].map(|name| style.join(&home, name)));
        self.never.retain(|p| style.can_close(p, &home));
        self.never.sort();
        self.never.dedup();
        Some(self)
    }

    /// `rel` uses `/` on both systems. `None` for a base that is missing here.
    pub fn join(&self, base: Base, rel: &str) -> Option<PathBuf> {
        let root = match base {
            Base::Home => Some(&self.home),
            Base::Cache => self.cache.as_ref(),
            Base::Data => self.data.as_ref(),
            Base::Local => self.local.as_ref(),
            Base::Roaming => self.roaming.as_ref(),
            Base::ProgramData => self.program_data.as_ref(),
            Base::System => self.system.as_ref(),
            Base::Downloads => self.downloads.as_ref(),
        }?;
        Some(self.style.join(root, rel))
    }

    /// The folder of a WSL disk, only if it is where WSL itself puts one:
    /// `Packages\<x>\LocalState` or `wsl\<x>` in `Local`. Docker's disks and a
    /// folder of the user's choice are not.
    #[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
    pub fn wsl_disk(&self, base_path: &str) -> Option<PathBuf> {
        let path = PathBuf::from(without_verbatim(base_path)?);
        if !self.style.is_clean(&path) {
            return None;
        }
        let rest: Vec<&[u8]> = self.style.below(&path, self.local.as_ref()?)?.collect();
        let same = |part: &[u8], name: &str| self.style.same(part, name.as_bytes());
        let known = match rest.as_slice() {
            [first, _, last] => same(first, "Packages") && same(last, "LocalState"),
            [first, _] => same(first, "wsl"),
            _ => false,
        };
        known.then_some(path)
    }
}

/// Windows: the same drive letter. A path without one is on no drive.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn same_drive(a: &Path, b: &Path) -> bool {
    let letter = |p: &Path| {
        Style::Windows
            .is_clean(p)
            .then(|| p.as_os_str().as_encoded_bytes()[0].to_ascii_uppercase())
    };
    letter(a).is_some() && letter(a) == letter(b)
}

/// `\\?\C:\x` as `C:\x`. `None` for a path of another computer (`\\?\UNC\…`) or
/// of a volume without a letter.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn without_verbatim(path: &str) -> Option<&str> {
    let plain = path.strip_prefix(r"\\?\").unwrap_or(path);
    Style::Windows.is_clean(Path::new(plain)).then_some(plain)
}

/// What Linux says about the volume of a folder.
#[cfg(any(test, target_os = "linux"))]
#[derive(Clone, Copy, Debug)]
pub struct Volume {
    pub device: u64,
    /// `statfs`: the kind of file system, and its size in blocks.
    pub kind: u32,
    pub blocks: u64,
}

/// `/var` counts only when it is on the volume that the card shows. Fedora has
/// the home and `/var` in two parts of one btrfs, with two device numbers.
#[cfg(any(test, target_os = "linux"))]
pub fn same_volume(a: Volume, b: Volume) -> bool {
    const BTRFS: u32 = 0x9123_683E;
    a.device == b.device || (a.kind == BTRFS && b.kind == BTRFS && a.blocks == b.blocks)
}

/// A file system of another computer, or of a program that may fetch the files
/// (cloud folders are FUSE): never read. Values of `linux/magic.h` and of the
/// file systems' own sources.
#[cfg(any(test, target_os = "linux"))]
pub fn is_remote(kind: u32) -> bool {
    matches!(
        kind,
        0x6969          // NFS
        | 0x517B        // SMB
        | 0xFE53_4D42   // SMB2
        | 0xFF53_4D42   // CIFS
        | 0x0102_1997   // 9P
        | 0x6573_5546   // FUSE
        | 0x5346_414F   // AFS
        | 0x6B41_4653   // AFS of the kernel
        | 0x00C3_6400   // Ceph
        | 0x0187 // autofs
    )
}

#[cfg(test)]
#[path = "bases_tests.rs"]
mod tests;
