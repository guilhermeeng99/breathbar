//! PURE: the path gate of Windows and Linux (SPEC-0034 §3.6), the sibling of
//! `gate.rs`. It compares text only and refuses by default.

use std::path::Path;

use super::bases::{Base, Bases, Style};
use super::{AccessContext, BlockReason, Gate};

/// `EPERM` and `EACCES` of Linux.
const NO_PERMISSION: [i32; 2] = [1, 13];

/// The one folder that only root can read and that is still worth a line in the
/// list of places without access, because it is often the largest.
const DOCKER: &str = "/var/lib/docker";

/// The only places outside the user's own folders.
const WINDOWS_PLACES: &[(Base, &str)] = &[
    (Base::System, "$Recycle.Bin"),
    (Base::System, "Windows/SoftwareDistribution/Download"),
    (Base::System, "Windows.old"),
    (Base::System, "$WINDOWS.~BT"),
    (Base::ProgramData, "Microsoft/VisualStudio/Packages"),
    (Base::ProgramData, "DockerDesktop/vm-data"),
];
const LINUX_PLACES: &[(Base, &str)] = &[
    (Base::System, "lib/flatpak"),
    (Base::System, "lib/snapd/snaps"),
    (Base::System, "lib/docker"),
    (Base::System, "lib/systemd/coredump"),
    (Base::System, "cache/apt/archives"),
    (Base::System, "cache/dnf"),
    (Base::System, "cache/libdnf5"),
    (Base::System, "cache/pacman/pkg"),
    (Base::System, "log/journal"),
];

/// A cloud folder of a second account is `OneDrive - <company>`, and only the
/// first one is in the environment.
fn is_onedrive(path: &Path, bases: &Bases) -> bool {
    const NAME: &[u8] = b"OneDrive";
    bases.style == Style::Windows
        && bases
            .style
            .below(path, &bases.home)
            .and_then(|mut rest| rest.next())
            .is_some_and(|top| {
                top.get(..NAME.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(NAME))
            })
}

fn below_downloads(path: &Path, bases: &Bases) -> bool {
    let downloads = bases.downloads.as_ref();
    downloads.is_some_and(|d| bases.style.is_below(path, d))
}

/// The rules in their order: the user's own folders come first, so a base that
/// is inside one of them stays closed.
fn verdict(path: &Path, ctx: &AccessContext, bases: &Bases) -> Gate {
    let style = bases.style;
    let below = |base: &Path| style.is_below(path, base);
    if !style.is_clean(path) || bases.never.iter().any(|n| below(n)) || is_onedrive(path, bases) {
        return Gate::Skip;
    }
    if below_downloads(path, bases) {
        return if ctx.scan_downloads {
            Gate::Open
        } else {
            Gate::Blocked(BlockReason::DownloadsNotAllowed)
        };
    }
    let own = [&bases.cache, &bases.data, &bases.local, &bases.roaming];
    if below(&bases.home) || own.into_iter().flatten().any(|b| below(b)) {
        return Gate::Open;
    }
    let places = match style {
        Style::Windows => WINDOWS_PLACES,
        Style::Linux => LINUX_PLACES,
    };
    let known = places
        .iter()
        .filter_map(|(base, rel)| bases.join(*base, rel))
        .any(|place| below(&place));
    if known { Gate::Open } else { Gate::Skip }
}

/// The verdict for `path`; callers open that same path.
pub fn gate(path: &Path, ctx: &AccessContext) -> Gate {
    verdict(path, ctx, &Bases::of(&ctx.home))
}

/// The verdict for a directory of the `node_modules` search. Downloads has its
/// own row, so the search never counts it a second time.
pub fn search_gate(path: &Path, ctx: &AccessContext) -> Gate {
    let bases = Bases::of(&ctx.home);
    if below_downloads(path, &bases) {
        return Gate::Skip;
    }
    verdict(path, ctx, &bases)
}

/// Whether `path` is where the scanner may look at all.
pub fn inside(path: &Path, ctx: &AccessContext) -> bool {
    gate(path, ctx) != Gate::Skip
}

fn is_closed_docker(code: i32, root: &Path) -> bool {
    root == Path::new(DOCKER) && NO_PERMISSION.contains(&code)
}

/// A root that does not open is left out, whatever the error, except the Docker
/// folder that only root can read.
pub fn root_is_absent(code: i32, root: &Path) -> bool {
    !is_closed_docker(code, root)
}

/// `None` = not a matter of permission.
pub fn classify_root_errno(code: i32, root: &Path, _ctx: &AccessContext) -> Option<BlockReason> {
    is_closed_docker(code, root).then_some(BlockReason::System)
}

#[cfg(test)]
#[path = "gate_other_tests.rs"]
mod tests;
