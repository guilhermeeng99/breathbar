//! The user's folders on Linux (SPEC-0034 §3.5): the XDG folders, with the names
//! that the desktop translated. Their links are followed by hand: this runs at
//! every start, and must neither mount anything nor wait for a server.

use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rustix::fs::statfs;

use super::{Bases, Style, Volume, same_volume};
use crate::privacy::nofollow;
use crate::privacy::resolve::resolve;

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

/// The home, open, with both of its names: `$HOME` may go through a link.
struct Home {
    fd: Option<OwnedFd>,
    path: PathBuf,
    named: PathBuf,
}

impl Home {
    /// The session lives in this folder, so it is there and answers.
    fn open(named: PathBuf) -> Option<Self> {
        let path = named.canonicalize().ok()?;
        Some(Self {
            // `None` on another computer: then nothing below it is looked at.
            fd: nofollow::open_home(&path).ok(),
            path,
            named,
        })
    }

    /// Where `path` really is. `None` when it is not there, or not inside the
    /// home and on its file system: the reader opens nothing else.
    fn real(&self, path: &Path) -> Option<PathBuf> {
        let fd = self.fd.as_ref()?;
        resolve(Style::Linux, &[&self.path, &self.named], path, |at| {
            nofollow::look(fd, &self.path, at).ok()
        })
    }
}

pub fn find() -> Option<Bases> {
    let home = Home::open(dirs::home_dir()?)?;
    let real = |path: Option<PathBuf>| home.real(&path?);
    let on_home = volume(&home.path)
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
        Some(home.path.join("Desktop")),
        Some(home.path.join("Documents")),
    ]
    .into_iter()
    .flatten()
    .flat_map(|p| [real(Some(p.clone())), Some(p)])
    .flatten()
    .collect();
    let downloads = dirs::download_dir().unwrap_or_else(|| home.path.join("Downloads"));
    let real_downloads = home.real(&downloads);
    Bases {
        style: Style::Linux,
        cache: real(dirs::cache_dir()),
        data: real(dirs::data_dir()),
        local: None,
        roaming: None,
        program_data: None,
        system: on_home.then(|| VAR.into()),
        downloads: None,
        never,
        home: home.path,
    }
    .with_downloads(downloads, real_downloads)
    .checked()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::privacy::resolve::Look;
    use crate::storage_scan::reader_tests::Fixture;

    #[test]
    fn links_are_followed_inside_the_home_only() {
        let home = Fixture::new("bases");
        home.file("Files/docs/x", 1);
        home.file(".cache/x", 1);
        let link = |target: &str, name: &str| symlink(target, home.at(name)).unwrap();
        link("Files/docs", "Documents");
        link(home.at("Files").to_str().unwrap(), "Music");
        // Another mount, a loop, and nothing.
        link("/proc/self", "Pictures");
        link("Videos", "Videos");
        link("nothing", "Public");
        // `$HOME` with another name.
        let named = home.at("other name");
        symlink(&home.0, &named).unwrap();
        let open = Home::open(named.clone()).unwrap();
        assert_eq!(open.path, home.0);
        for (path, want) in [
            (".cache", Some(".cache")),
            ("Documents", Some("Files/docs")),
            ("Music", Some("Files")),
            ("Music/docs", Some("Files/docs")),
            ("Pictures", None),
            ("Videos", None),
            ("Public", None),
            ("missing", None),
        ] {
            let want = want.map(|rel| home.at(rel));
            assert_eq!(open.real(&home.at(path)), want, "{path}");
            assert_eq!(open.real(&named.join(path)), want, "{path}");
        }
        assert_eq!(open.real(Path::new("/proc/self")), None);
    }

    /// Another mount below the base, which only the kernel can tell.
    #[test]
    fn another_mount_is_not_looked_into() {
        let root = Path::new("/");
        let fd = nofollow::open_home(root).unwrap();
        let look = |path: &str| nofollow::look(&fd, root, Path::new(path));
        assert_eq!(look("/proc"), Err(libc::EXDEV));
        assert_eq!(look("/etc"), Ok(Look::Itself));
        let check = |path: &str| nofollow::check_names(&fd, root, Path::new(path));
        assert_eq!(check("/proc/self"), Err(libc::EXDEV));
        assert_eq!(check("/etc"), Ok(()));
        assert_eq!(check("/"), Ok(()));
    }
}
