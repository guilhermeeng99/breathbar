//! PURE: the icon that a desktop file names (SPEC-0032 §3.8).

use std::path::PathBuf;

/// `Icon=` of a desktop file.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Icon {
    /// An image file.
    File(PathBuf),
    /// A name in the icon theme.
    Name(String),
}

/// `Icon=` of the group `[Desktop Entry]`; the groups after it are the actions
/// of the app, with icons of their own.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn icon(text: &str) -> Option<Icon> {
    let value = text
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim_end() == "Icon").then(|| unescaped(value.trim_start()))
        })?;
    if value.starts_with('/') {
        return Some(Icon::File(PathBuf::from(value)));
    }
    // Old files name an image of the theme with its ending.
    let name = [".png", ".svg", ".xpm"]
        .iter()
        .find_map(|ending| value.strip_suffix(ending))
        .unwrap_or(&value);
    (!name.is_empty() && !name.contains('/')).then(|| Icon::Name(name.to_owned()))
}

/// The escapes of a value: `\s` is a space, `\\` a backslash.
fn unescaped(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> Option<Icon> {
        Some(Icon::Name(text.into()))
    }

    #[test]
    fn names_and_files() {
        let firefox = "#!/usr/bin/env xdg-open\n[Desktop Entry]\nType=Application\n\
            Name=Firefox\nIcon[pt_BR]=raposa\nIconic=no\nIcon=firefox\nExec=firefox %u\n\n\
            [Desktop Action new-window]\nName=New Window\nIcon=window-new\n";
        assert_eq!(icon(firefox), name("firefox"));
        assert_eq!(
            icon("[Desktop Entry]\r\nIcon = org.gnome.Nautilus\r\n"),
            name("org.gnome.Nautilus")
        );
        // An old one, with the ending; one with a dot that is no ending.
        assert_eq!(icon("[Desktop Entry]\nIcon=gimp.png"), name("gimp"));
        assert_eq!(icon("[Desktop Entry]\nIcon=app.v2"), name("app.v2"));
        assert_eq!(
            icon("[Desktop Entry]\nIcon=/snap/code/x/com.visualstudio.code.png\n"),
            Some(Icon::File("/snap/code/x/com.visualstudio.code.png".into()))
        );
        assert_eq!(
            icon("[Desktop Entry]\nIcon=/opt/My\\sApp/a\\\\b.png\n"),
            Some(Icon::File("/opt/My App/a\\b.png".into()))
        );
    }

    #[test]
    fn no_icon() {
        for text in [
            "",
            "Icon=early\n[Desktop Entry]\nName=X\n",
            "[Desktop Entry]\nName=X\n[Desktop Action a]\nIcon=action\n",
            "[Desktop Entry]\nIcon=\n",
            "[Desktop Entry]\n# Icon=comment\n",
            "[Desktop Entry]\nIcon=../../home/x.png\n",
            "[Desktop Entry]\nIcon=.png\n",
        ] {
            assert_eq!(icon(text), None, "{text:?}");
        }
    }
}
