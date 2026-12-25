//! The user's folders on Windows (SPEC-0034 §3.5).

use std::path::{Path, PathBuf};

use super::{Bases, Style, same_drive, without_verbatim};

/// `path` with every link resolved. A folder that is not on the drive of
/// `system` by its text is never touched: it may be on a server that does not
/// answer.
fn canonical(path: Option<PathBuf>, system: &Path) -> Option<PathBuf> {
    let path = path.filter(|p| same_drive(p, system))?;
    let real = path.canonicalize().ok()?;
    let plain = PathBuf::from(without_verbatim(real.to_str()?)?);
    same_drive(&plain, system).then_some(plain)
}

pub fn find() -> Option<Bases> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
    // `C:` in the variable, `C:\` here.
    let mut system = std::env::var_os("SystemDrive")?;
    system.push("\\");
    let system = PathBuf::from(system);
    // The card shows the drive of Windows, so a home elsewhere is not scanned.
    let home = canonical(dirs::home_dir(), &system)?;
    // By name and where the name leads: `Documents` may be a junction. This only
    // resolves names; no folder is listed.
    let never = [
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::picture_dir(),
        dirs::audio_dir(),
        dirs::video_dir(),
        dirs::public_dir(),
        dirs::template_dir(),
        folder("OneDrive"),
        folder("OneDriveConsumer"),
        folder("OneDriveCommercial"),
    ]
    .into_iter()
    .flatten()
    .flat_map(|p| [Some(p.clone()), canonical(Some(p), &system)])
    .flatten()
    .collect();
    let downloads = dirs::download_dir().unwrap_or_else(|| home.join("Downloads"));
    Bases {
        style: Style::Windows,
        cache: None,
        data: None,
        local: canonical(dirs::data_local_dir(), &system),
        roaming: canonical(dirs::data_dir(), &system),
        program_data: canonical(folder("ProgramData"), &system),
        downloads: canonical(Some(downloads), &system),
        system: Some(system),
        home,
        never,
    }
    .checked()
}
