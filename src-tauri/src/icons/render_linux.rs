//! One app icon → a 40 × 40 px PNG on Linux (SPEC-0032 §3.8). GTK drawing:
//! call on the main thread only.

use std::path::{Path, PathBuf};
use std::sync::Once;

use gtk::gdk_pixbuf::Pixbuf;
use gtk::prelude::IconThemeExt;

use super::desktop_icon::{Icon, icon};
#[cfg(test)]
pub use super::png_url::DATA_URL_PREFIX;
pub use super::png_url::encode;

/// The panel draws icons at 20 px, on screens of up to 200 %.
const SIDE: i32 = 40;
/// Larger files are no desktop file and no icon. The main thread reads them.
const MAX_ENTRY: u64 = 1 << 20;
const MAX_IMAGE: u64 = 8 << 20;

/// `data:image/png;base64,…` of the icon that the desktop file names; `None`
/// on any failure.
pub fn data_url(path: &Path) -> Option<String> {
    png(path).map(|bytes| encode(&bytes))
}

/// `path` is also the program itself, for a row with no desktop entry.
fn png(path: &Path) -> Option<Vec<u8>> {
    if path.extension()? != "desktop" || !is_small_file(path, MAX_ENTRY) {
        return None;
    }
    let text = std::fs::read(path).ok()?;
    let image = match icon(&String::from_utf8_lossy(&text))? {
        Icon::File(file) if is_small_file(&file, MAX_IMAGE) => {
            Pixbuf::from_file_at_scale(file, SIDE, SIDE, true).ok()?
        }
        Icon::File(_) => return None,
        Icon::Name(name) => themed(&name)?,
    };
    image.save_to_bufferv("png", &[]).ok()
}

/// A pipe or a device would block the main thread.
fn is_small_file(path: &Path, max: u64) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= max)
}

fn themed(name: &str) -> Option<Pixbuf> {
    static FLATPAK: Once = Once::new();
    if !gtk::is_initialized_main_thread() {
        return None;
    }
    let theme = gtk::IconTheme::default()?;
    FLATPAK.call_once(|| {
        flatpak_icons()
            .iter()
            .for_each(|dir| theme.append_search_path(dir))
    });
    let found = theme.lookup_icon(name, SIDE, gtk::IconLookupFlags::FORCE_SIZE)?;
    found.load_icon().ok()
}

/// Where Flatpak puts the icons of its apps, for one user and for all. The
/// desktop adds them to its own search path, and not every start of ours has it.
fn flatpak_icons() -> Vec<PathBuf> {
    let data = [dirs::data_dir(), Some(PathBuf::from("/var/lib"))];
    let folder = |base: PathBuf| base.join("flatpak/exports/share/icons");
    data.into_iter().flatten().map(folder).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of this test, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let id = std::process::id();
            let dir = std::env::temp_dir().join(format!("breathbar-icon-{name}-{id}"));
            std::fs::create_dir_all(&dir).expect("a folder");
            Self(dir)
        }

        fn desktop(&self, icon: &str) -> PathBuf {
            let file = self.0.join("app.desktop");
            let text = format!("[Desktop Entry]\nType=Application\nName=X\nIcon={icon}\n");
            std::fs::write(&file, text).expect("a desktop file");
            file
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn size(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().expect("4 bytes"));
        (number(16), number(20))
    }

    /// AC-13. A file needs no GTK, only its image library.
    #[test]
    fn a_file_named_in_a_desktop_file() {
        let folder = Folder::new("file");
        let ours = concat!(env!("CARGO_MANIFEST_DIR"), "/icons/128x128.png");
        let bytes = png(&folder.desktop(ours)).expect("an icon");
        assert_eq!(size(&bytes), (40, 40));
        let url = data_url(&folder.desktop(ours)).expect("a URL");
        assert!(url.starts_with(DATA_URL_PREFIX));
    }

    #[test]
    fn no_icon_and_no_error() {
        let folder = Folder::new("none");
        let missing = folder.0.join("missing.png");
        assert_eq!(png(&folder.desktop(&missing.to_string_lossy())), None);
        // The desktop file itself is no image.
        let text = folder.0.join("app.desktop");
        assert_eq!(png(&folder.desktop(&text.to_string_lossy())), None);
        // A device never ends.
        assert_eq!(png(&folder.desktop("/dev/zero")), None);
        assert_eq!(png(Path::new("/usr/bin/env")), None);
        assert_eq!(png(Path::new("python3")), None);
        assert_eq!(png(&folder.0.join("gone.desktop")), None);
    }
}

#[cfg(test)]
#[path = "live_ci_linux.rs"]
mod live_ci;
