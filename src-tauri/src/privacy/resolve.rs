//! PURE: follows the links in the path of a user folder by hand (SPEC-0034
//! §3.5). The system would follow them wherever they lead: that can mount a
//! folder of another computer, or wait for a server that is off. Here a link that
//! leads out is known by its text, and nobody looks where it leads.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use super::bases::{Style, without_verbatim};

/// As many as Linux follows in one path.
const MAX_LINKS: u32 = 40;

/// What is at a place, without following it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    /// A folder or a file.
    Itself,
    /// The text of a link.
    Link(PathBuf),
}

/// The names in `text`, and whether they start at the root (else: at the folder
/// of the link). `None` for a place outside `roots`, which are all names of one
/// folder, and for a name that is not UTF-8.
fn names(style: Style, text: &Path, roots: &[&Path]) -> Option<(bool, Vec<String>)> {
    let bytes = text.as_os_str().as_encoded_bytes();
    // `\\?\C:\x` is `C:\x`; every other `\\` is another computer or a volume.
    let text = match style {
        Style::Windows if bytes.starts_with(br"\\") => Path::new(without_verbatim(text.to_str()?)?),
        _ => text,
    };
    let bytes = text.as_os_str().as_encoded_bytes();
    let absolute = match style {
        Style::Windows => matches!(bytes, [b'\\' | b'/', ..] | [_, b':', ..]),
        Style::Linux => bytes.first() == Some(&b'/'),
    };
    let parts: Vec<&[u8]> = if absolute {
        let mut below = roots.iter().filter_map(|root| style.below(text, root));
        below.next()?.collect()
    } else {
        style.parts(text).collect()
    };
    let names = parts.into_iter().map(|part| {
        let name = str::from_utf8(part).ok()?;
        // `name:stream` is no folder.
        (style == Style::Linux || !name.contains(':')).then(|| name.to_owned())
    });
    Some((absolute, names.collect::<Option<_>>()?))
}

/// `path` with every link followed. `roots` are the names of one real folder, the
/// first without a link in it. `None` when the path is not inside, or leaves it,
/// or when `look` finds nothing. `look` is asked for one name after the other, so
/// everything above the place that it gets is a real folder.
pub fn resolve(
    style: Style,
    roots: &[&Path],
    path: &Path,
    mut look: impl FnMut(&Path) -> Option<Look>,
) -> Option<PathBuf> {
    let root = roots.first()?;
    let (true, todo) = names(style, path, roots)? else {
        return None;
    };
    let mut todo = VecDeque::from(todo);
    let mut real: Vec<String> = Vec::new();
    let mut links = 0;
    while let Some(name) = todo.pop_front() {
        match name.as_str() {
            "." => continue,
            ".." => {
                real.pop()?;
                continue;
            }
            _ => real.push(name),
        }
        let Look::Link(target) = look(&style.join(root, &real.join("/")))? else {
            continue;
        };
        links += 1;
        if links > MAX_LINKS {
            return None;
        }
        let (absolute, names) = names(style, &target, roots)?;
        if absolute {
            real.clear();
        } else {
            real.pop();
        }
        for name in names.into_iter().rev() {
            todo.push_front(name);
        }
    }
    Some(style.join(root, &real.join("/")))
}

/// The cloud folders of Windows. The gate refuses them with all that is in them,
/// so nobody looks there either: that could already ask the program of the cloud.
#[cfg(any(test, target_os = "windows"))]
pub struct Clouds(pub Vec<PathBuf>);

#[cfg(any(test, target_os = "windows"))]
impl Clouds {
    /// `named` comes from variables, which may be empty or wrong. Every place is
    /// below an empty path, so with one the home itself would not be looked at.
    pub fn new(named: impl IntoIterator<Item = PathBuf>, home: &Path) -> Self {
        let mut named: Vec<PathBuf> = named.into_iter().collect();
        named.retain(|folder| Style::Windows.can_close(folder, home));
        Self(named)
    }

    /// Whether `path` is in one of them. They themselves may be looked at.
    pub fn hold(&self, path: &Path) -> bool {
        let mut inside = self.0.iter().filter_map(|c| Style::Windows.below(path, c));
        inside.any(|mut rest| rest.next().is_some())
    }
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;
