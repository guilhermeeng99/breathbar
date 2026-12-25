//! The user's folders on Linux (SPEC-0034 §3.5): the XDG folders, with the names
//! that the desktop translated.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rustix::fs::statfs;

use super::{Bases, Style, Volume, same_volume};

const VAR: &str = "/var";

/// `None` when it is not a real folder (a link neither).
fn volume(path: &Path) -> Option<Volume> {
    let meta = path.symlink_metadata().ok().filter(|m| m.is_dir())?;
    let fs = statfs(path).ok()?;
    Some(Volume {
        device: meta.dev(),
        // The kernel's number is 32 bits in a wider, signed field.
        kind: fs.f_type as u32,
        blocks: fs.f_blocks,
    })
}

pub fn find() -> Option<Bases> {
    let real = |path: Option<PathBuf>| path?.canonicalize().ok();
    let home = real(dirs::home_dir())?;
    let on_home = volume(&home)
        .zip(volume(Path::new(VAR)))
        .is_some_and(|(home, var)| same_volume(home, var));
    // By name and where the name leads: `Documents` may be a link.
    let never = [
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::picture_dir(),
        dirs::audio_dir(),
        dirs::video_dir(),
        dirs::public_dir(),
        dirs::template_dir(),
        Some(home.join("Desktop")),
        Some(home.join("Documents")),
    ]
    .into_iter()
    .flatten()
    .flat_map(|p| [Some(p.clone()), real(Some(p))])
    .flatten()
    .collect();
    let downloads = dirs::download_dir().unwrap_or_else(|| home.join("Downloads"));
    Bases {
        style: Style::Linux,
        cache: real(dirs::cache_dir()),
        data: real(dirs::data_dir()),
        local: None,
        roaming: None,
        program_data: None,
        system: on_home.then(|| VAR.into()),
        downloads: real(Some(downloads)),
        home,
        never,
    }
    .checked()
}
