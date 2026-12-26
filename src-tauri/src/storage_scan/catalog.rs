//! The category table (SPEC-0018 §3.4), pure. Roots are relative to the home;
//! the order is the scan order. Path policy is not here: `privacy::gate`
//! decides what may be touched. Carve-outs are derived from the table.

use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
pub use super::catalog_linux::CATALOG;
#[cfg(target_os = "windows")]
pub use super::catalog_windows::CATALOG;
use super::{CategoryId, PartId};
#[cfg(any(test, not(target_os = "macos")))]
use crate::privacy::bases::{Base, Bases};

/// A root below the home, or below one of the bases of the other systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Root {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Fixed(&'static str),
    /// Every `Library/Developer/Xcode/*DeviceSupport` directory, expanded by the
    /// walker (and by the cache path rebuild).
    #[cfg(target_os = "macos")]
    DeviceSupportGlob,
    /// The place below a base (SPEC-0034 §3.5).
    #[cfg(any(test, not(target_os = "macos")))]
    #[allow(dead_code)] // SPEC-0034 fills the catalogs
    In(Base, &'static str),
    /// Every folder directly below the first place, then the second one in it.
    #[cfg(any(test, not(target_os = "macos")))]
    #[allow(dead_code)]
    Each(Base, &'static str, &'static str),
    /// The disks of Linux on Windows, where the system says they are.
    #[cfg(any(test, not(target_os = "macos")))]
    #[allow(dead_code)]
    WslDisks,
}

/// One catalog unit `(category, part)`: the granularity of `BlockedPlace`.
#[derive(Clone, Copy, Debug)]
pub struct Unit {
    pub category: CategoryId,
    pub part: Option<PartId>,
    pub roots: &'static [Root],
}

/// The parent of the `deviceSupport` glob.
#[cfg(target_os = "macos")]
pub const XCODE_DIR: &str = "Library/Developer/Xcode";

/// `*DeviceSupport` (e.g. `iOS DeviceSupport`, `watchOS DeviceSupport`).
#[cfg(target_os = "macos")]
pub fn is_device_support(name: &[u8]) -> bool {
    name.len() > b"DeviceSupport".len() && name.ends_with(b"DeviceSupport")
}

#[cfg(target_os = "macos")]
const fn unit(category: CategoryId, part: Option<PartId>, roots: &'static [Root]) -> Unit {
    Unit {
        category,
        part,
        roots,
    }
}

#[cfg(target_os = "macos")]
use CategoryId as C;
#[cfg(target_os = "macos")]
use PartId as P;
#[cfg(target_os = "macos")]
use Root::Fixed as F;

/// Catalog order. `nodeModules` has no static root: a bounded search (§3.5).
#[cfg(target_os = "macos")]
pub const CATALOG: &[Unit] = &[
    unit(C::Trash, None, &[F(".Trash")]),
    unit(C::Downloads, None, &[F("Downloads")]),
    unit(C::AppCaches, None, &[F("Library/Caches")]),
    unit(
        C::Xcode,
        Some(P::DerivedData),
        &[F("Library/Developer/Xcode/DerivedData")],
    ),
    unit(
        C::Xcode,
        Some(P::Archives),
        &[F("Library/Developer/Xcode/Archives")],
    ),
    unit(C::Xcode, Some(P::DeviceSupport), &[Root::DeviceSupportGlob]),
    unit(
        C::Xcode,
        Some(P::Simulators),
        &[
            F("Library/Developer/CoreSimulator/Devices"),
            F("Library/Developer/CoreSimulator/Caches"),
        ],
    ),
    unit(C::PackageCaches, Some(P::Npm), &[F(".npm")]),
    unit(C::PackageCaches, Some(P::Yarn), &[F("Library/Caches/Yarn")]),
    unit(C::PackageCaches, Some(P::Pnpm), &[F("Library/pnpm/store")]),
    unit(C::PackageCaches, Some(P::Bun), &[F(".bun/install/cache")]),
    unit(
        C::PackageCaches,
        Some(P::Cargo),
        &[F(".cargo/registry"), F(".cargo/git")],
    ),
    unit(
        C::PackageCaches,
        Some(P::Gradle),
        &[F(".gradle/caches"), F(".gradle/wrapper/dists")],
    ),
    unit(C::PackageCaches, Some(P::Maven), &[F(".m2/repository")]),
    unit(C::PackageCaches, Some(P::Pip), &[F("Library/Caches/pip")]),
    unit(C::PackageCaches, Some(P::Go), &[F("go/pkg/mod")]),
    unit(
        C::PackageCaches,
        Some(P::Homebrew),
        &[F("Library/Caches/Homebrew")],
    ),
    unit(
        C::PackageCaches,
        Some(P::CocoaPods),
        &[F("Library/Caches/CocoaPods")],
    ),
    unit(
        C::Docker,
        None,
        &[F("Library/Containers/com.docker.docker/Data/vms")],
    ),
    unit(
        C::DeviceBackups,
        None,
        &[F("Library/Application Support/MobileSync/Backup")],
    ),
    unit(C::MailMessages, Some(P::MailData), &[F("Library/Mail")]),
    unit(
        C::MailMessages,
        Some(P::MessagesAttachments),
        &[F("Library/Messages/Attachments")],
    ),
    unit(C::NodeModules, None, &[]),
];

/// The path of a static root; `None` for one that `walk::expand` looks up.
pub fn path_of(root: &Root, home: &Path) -> Option<PathBuf> {
    match root {
        Root::Fixed(rel) => Some(home.join(rel)),
        #[cfg(target_os = "macos")]
        Root::DeviceSupportGlob => None,
        #[cfg(any(test, not(target_os = "macos")))]
        Root::In(base, rel) => Bases::of(home).join(*base, rel),
        #[cfg(any(test, not(target_os = "macos")))]
        Root::Each(..) | Root::WslDisks => None,
    }
}

/// The path shown for a blocked root (the `*DeviceSupport` glob shows as its
/// Xcode folder).
pub fn anchor(root: &Root, home: &Path) -> Option<PathBuf> {
    match root {
        Root::Fixed(rel) => Some(home.join(rel)),
        #[cfg(target_os = "macos")]
        Root::DeviceSupportGlob => Some(home.join(XCODE_DIR)),
        #[cfg(any(test, not(target_os = "macos")))]
        Root::In(base, rel) | Root::Each(base, rel, _) => Bases::of(home).join(*base, rel),
        #[cfg(any(test, not(target_os = "macos")))]
        Root::WslDisks => None,
    }
}

/// Category ids in catalog order, each once.
pub fn categories() -> Vec<CategoryId> {
    let mut out: Vec<CategoryId> = Vec::new();
    for u in CATALOG {
        if !out.contains(&u.category) {
            out.push(u.category);
        }
    }
    out
}

/// The units of `id`, in catalog order.
pub fn units(id: CategoryId) -> impl Iterator<Item = &'static Unit> {
    CATALOG.iter().filter(move |u| u.category == id)
}

/// Categories reported with `parts`.
pub fn is_multi_part(id: CategoryId) -> bool {
    units(id).any(|u| u.part.is_some())
}

/// The static roots of `id` (one part, or every part with `None`). The
/// `deviceSupport` glob is not expanded here.
pub fn roots(id: CategoryId, part: Option<PartId>, home: &Path) -> Vec<PathBuf> {
    units(id)
        .filter(|u| part.is_none() || u.part == part)
        .flat_map(|u| u.roots.iter())
        .filter_map(|r| path_of(r, home))
        .collect()
}

/// Other units' roots strictly below one of `unit`'s roots: skipped by its walk
/// (so `appCaches` leaves `Yarn`, `pip`, `Homebrew` and `CocoaPods` to
/// `packageCaches`).
pub fn carve_outs(unit: &Unit, home: &Path) -> Vec<PathBuf> {
    let own: Vec<PathBuf> = static_roots(unit, home);
    CATALOG
        .iter()
        .filter(|u| !std::ptr::eq(*u, unit))
        .flat_map(|u| static_roots(u, home))
        .filter(|r| own.iter().any(|o| r != o && r.starts_with(o)))
        .collect()
}

fn static_roots(unit: &Unit, home: &Path) -> Vec<PathBuf> {
    unit.roots.iter().filter_map(|r| path_of(r, home)).collect()
}
