//! The path gate (SPEC-0019 §3.3, contract owner; written first by SPEC-0018):
//! the one place the "which paths may be touched" policy lives. Pure: no I/O,
//! no normalisation. A path with a `.` or `..` component, or a relative path,
//! is `Skip`, so the verdict always describes the exact path the kernel walks.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::{AccessContext, BlockReason, FdaState, Gate};

/// The non-empty `/`-separated segments of an absolute path, or `None` for a
/// relative path or one with a `.` or `..` segment. Reads the raw bytes:
/// `Path::components` would silently drop a `.`.
fn segments(path: &Path) -> Option<Vec<&[u8]>> {
    let bytes = path.as_os_str().as_bytes();
    if bytes.first() != Some(&b'/') {
        return None;
    }
    let mut out = Vec::new();
    for seg in bytes.split(|b| *b == b'/') {
        match seg {
            b"" => {}
            b"." | b".." => return None,
            s => out.push(s),
        }
    }
    Some(out)
}

/// The segments of `path` below `home` (component-wise), `None` when the path
/// is not clean or not inside the home.
fn below_home<'a>(path: &'a Path, home: &Path) -> Option<Vec<&'a [u8]>> {
    let path = segments(path)?;
    let home = segments(home)?;
    if path.len() < home.len() || path[..home.len()] != home[..] {
        return None;
    }
    Some(path[home.len()..].to_vec())
}

/// `rel` starts with `prefix`, segment by segment, ASCII case-insensitively
/// (the default APFS volume is case-insensitive: `~/DESKTOP` is `~/Desktop`).
fn starts(rel: &[&[u8]], prefix: &[&str]) -> bool {
    rel.len() >= prefix.len()
        && rel
            .iter()
            .zip(prefix)
            .all(|(seg, want)| seg.eq_ignore_ascii_case(want.as_bytes()))
}

/// Never touched, never reported: folder prompts, iCloud, Photos, Contacts,
/// Calendars, and the Apple media caches below `~/Library/Caches` (SPEC-0018
/// AC-12 run, 2026-12-20: walking `Library/Caches` raised a
/// `kTCCServiceMediaLibrary` prompt; the exact folder is not logged, so every
/// Music/TV/iTunes cache is skipped).
const SKIP: &[&[&str]] = &[
    &["Desktop"],
    &["Documents"],
    &["Library", "Mobile Documents"],
    &["Library", "CloudStorage"],
    &["Library", "Application Support", "AddressBook"],
    &["Library", "Calendars"],
    &["Library", "Caches", "com.apple.AMPLibraryAgent"],
    &["Library", "Caches", "com.apple.iTunes"],
    &["Library", "Caches", "com.apple.iTunesCloud"],
    &["Library", "Caches", "com.apple.itunescloudd"],
    &["Library", "Caches", "com.apple.Music"],
    &["Library", "Caches", "com.apple.podcasts"],
    &["Library", "Caches", "com.apple.TV"],
    &["Library", "Caches", "tvapp_bag"],
];

/// Open only with Full Disk Access: other apps' containers and the FDA-only
/// places (TCC-protected; they fail with a silent `EPERM`, but nothing gains
/// from touching them).
const FDA_ONLY: &[&[&str]] = &[
    &["Library", "Containers"],
    &["Library", "Group Containers"],
    &[".Trash"],
    &["Library", "Mail"],
    &["Library", "Messages"],
    &["Library", "Application Support", "MobileSync"],
    &["Library", "Safari"],
];

const DOWNLOADS: &[&str] = &["Downloads"];

fn is_photos_library(seg: &[u8]) -> bool {
    const EXT: &[u8] = b".photoslibrary";
    seg.len() >= EXT.len() && seg[seg.len() - EXT.len()..].eq_ignore_ascii_case(EXT)
}

fn fda_gated(rel: &[&[u8]]) -> bool {
    FDA_ONLY.iter().any(|p| starts(rel, p))
}

/// The verdict for `path`; callers make the syscall on that same path.
pub fn gate(path: &Path, ctx: &AccessContext) -> Gate {
    let Some(rel) = below_home(path, &ctx.home) else {
        // Relative, `.`/`..`, `/Volumes/*` and anything outside the home.
        return Gate::Skip;
    };
    if rel.iter().any(|s| is_photos_library(s)) || SKIP.iter().any(|p| starts(&rel, p)) {
        return Gate::Skip;
    }
    if starts(&rel, DOWNLOADS) {
        return if ctx.downloads_denied {
            Gate::Blocked(BlockReason::DownloadsDenied)
        } else if ctx.scan_downloads {
            Gate::Open
        } else {
            Gate::Blocked(BlockReason::DownloadsNotAllowed)
        };
    }
    if fda_gated(&rel) && ctx.fda != FdaState::Granted {
        return Gate::Blocked(BlockReason::FullDiskAccess);
    }
    Gate::Open
}

/// The verdict for a directory of the `node_modules` search: the same as `gate`.
pub fn search_gate(path: &Path, ctx: &AccessContext) -> Gate {
    gate(path, ctx)
}

/// Whether `path` is where the scanner may look at all: below the home.
pub fn inside(path: &Path, ctx: &AccessContext) -> bool {
    path.starts_with(&ctx.home)
}

/// Whether an `open`/`stat` error on a catalog root means that the root is not
/// there: missing, not a directory, or a symlink in any component below the
/// home (`ELOOP`).
pub fn root_is_absent(errno: i32, _root: &Path) -> bool {
    matches!(errno, libc::ENOENT | libc::ENOTDIR | libc::ELOOP)
}

/// For an `open`/`stat` error on a catalog root (or part root) that `gate`
/// allowed. `None` = not a privacy error (the scanner's normal error path).
/// Never called below a root.
pub fn classify_root_errno(errno: i32, root: &Path, ctx: &AccessContext) -> Option<BlockReason> {
    match errno {
        libc::EPERM => {
            let rel = below_home(root, &ctx.home).unwrap_or_default();
            if starts(&rel, DOWNLOADS) {
                Some(BlockReason::DownloadsDenied)
            } else if fda_gated(&rel) && ctx.fda != FdaState::Granted {
                Some(BlockReason::FullDiskAccess)
            } else {
                Some(BlockReason::System)
            }
        }
        libc::EACCES => Some(BlockReason::System),
        _ => None,
    }
}
