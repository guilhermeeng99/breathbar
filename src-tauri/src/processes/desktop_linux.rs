//! Parser of desktop entries (SPEC-0032 §3.7), after the Desktop Entry
//! Specification. PURE but for `parse`, which looks for the program on the disk.

use std::path::{Path, PathBuf};

use super::place::{file_name, is_shared_runtime};

/// One app that the desktop shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopEntry {
    pub id: String,
    pub file: PathBuf,
    pub name: String,
    /// The program of `Exec`, found through `PATH` with links resolved. `None`
    /// also when that program says nothing about the app (`flatpak`, `python3`).
    pub program: Option<PathBuf>,
    /// `Exec` has no argument but field codes.
    pub bare: bool,
    /// The app does not want to be in menus: often a second entry of the same.
    pub no_display: bool,
}

/// `None`: not an app to show. `langs` as `pt-BR`, most preferred first.
pub fn parse(id: &str, file: &Path, text: &str, langs: &[String]) -> Option<DesktopEntry> {
    parse_with(id, file, text, langs, &find_program)
}

/// `find` gives the file behind the first word of `Exec`, links resolved.
pub fn parse_with(
    id: &str,
    file: &Path,
    text: &str,
    langs: &[String],
    find: &dyn Fn(&str) -> Option<PathBuf>,
) -> Option<DesktopEntry> {
    let keys = main_group(text);
    let raw = |key: &str| keys.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let is_true = |key: &str| raw(key) == Some("true");
    if raw("Type") != Some("Application") || is_true("Hidden") || is_true("Terminal") {
        return None;
    }
    let (word, bare) = raw("Exec").map(command).unwrap_or((None, false));
    let program = word
        .filter(|word| identifies(file_name(word, '/')))
        .and_then(|word| find(&word))
        .filter(|path| identifies(&file_name_of(path)));
    let name = localized(&raw, langs).unwrap_or_else(|| match &program {
        Some(path) => file_name_of(path),
        None => id.to_owned(),
    });
    Some(DesktopEntry {
        id: id.to_owned(),
        file: file.to_owned(),
        name,
        program,
        bare,
        no_display: is_true("NoDisplay"),
    })
}

/// The keys of the group `[Desktop Entry]`, the only one that describes the app.
fn main_group(text: &str) -> Vec<(&str, &str)> {
    let lines = text.lines().map(str::trim);
    lines
        .skip_while(|line| *line != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim_end(), value.trim_start()))
        .collect()
}

/// `Name[ll_CC]`, `Name[ll]`, `Name`. The plain name is the English one, so for
/// a person who reads English no later language comes before it.
fn localized<'a>(raw: &dyn Fn(&str) -> Option<&'a str>, langs: &[String]) -> Option<String> {
    let text = |key: &str| {
        let name = raw(key).map(unescape)?;
        let name = name.trim();
        (!name.is_empty()).then(|| name.to_owned())
    };
    for lang in langs {
        let short = lang.split('-').next().unwrap_or(lang);
        let long = format!("Name[{}]", lang.replace('-', "_"));
        if let Some(name) = text(&long).or_else(|| text(&format!("Name[{short}]"))) {
            return Some(name);
        }
        if short.eq_ignore_ascii_case("en") {
            break;
        }
    }
    text("Name")
}

/// The escapes of a string value.
fn unescape(value: &str) -> String {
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
            Some('\\') => out.push('\\'),
            Some(other) => out.extend(['\\', other]),
            None => out.push('\\'),
        }
    }
    out
}

/// The program of an `Exec` value, after `env A=B`, and whether only field codes
/// (`%U`) follow it.
fn command(exec: &str) -> (Option<String>, bool) {
    let words = words(&unescape(exec));
    let mut words = words.into_iter().peekable();
    if words.peek().is_some_and(|w| file_name(w, '/') == "env") {
        words.next();
        while let Some(word) = words.next_if(|w| w.starts_with('-') || w.contains('=')) {
            // The only option with a value of its own.
            if matches!(word.as_str(), "-u" | "--unset") {
                words.next();
            }
        }
    }
    let program = words.next();
    let bare = words.all(|w| w.len() == 2 && w.starts_with('%'));
    (program, bare)
}

/// Splits at spaces, but not between double quotes, where `\` protects one sign.
fn words(exec: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            '\\' if quoted => word.get_or_insert_default().extend(chars.next()),
            c if c.is_whitespace() && !quoted => out.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    out
}

/// Programs that start or run other programs never say which app it is. Also
/// asked after links are resolved: `/snap/bin/firefox` is a link to `snap`.
fn identifies(program: &str) -> bool {
    const STARTERS: [&str; 14] = [
        "sh",
        "bash",
        "dash",
        "zsh",
        "fish",
        "ksh",
        "busybox",
        "env",
        "flatpak",
        "snap",
        "pkexec",
        "sudo",
        "gapplication",
        "",
    ];
    !STARTERS.contains(&program) && !is_shared_runtime(&program.to_lowercase())
}

fn file_name_of(path: &Path) -> String {
    super::paths::file_name(path)
}

/// The file that a word of `Exec` starts.
fn find_program(word: &str) -> Option<PathBuf> {
    if word.contains('/') {
        let absolute = word.starts_with('/').then_some(word)?;
        return std::fs::canonicalize(absolute).ok();
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .find_map(|folder| {
            let file = std::fs::canonicalize(folder.join(word)).ok()?;
            file.is_file().then_some(file)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chrome's own entry and one of its web apps, cut short.
    const CHROME: &str = "[Desktop Entry]\nVersion=1.0\nName=Google Chrome\nName[pt_BR]=Google Chrome (BR)\nExec=/usr/bin/google-chrome-stable %U\nStartupNotify=true\nTerminal=false\nIcon=google-chrome\nType=Application\nActions=new-window;\n\n[Desktop Action new-window]\nName=New Window\nExec=/usr/bin/google-chrome-stable --new\n";

    /// Links resolved as on a real computer.
    fn find(word: &str) -> Option<PathBuf> {
        let path = match file_name(word, '/') {
            "google-chrome-stable" => "/opt/google/chrome/google-chrome",
            "libreoffice" => "/usr/lib/libreoffice/program/soffice",
            "firefox" if word.starts_with("/snap") => "/usr/bin/snap",
            "x-www" => "/usr/bin/python3.12",
            "gone" => return None,
            name => return Some(PathBuf::from(format!("/usr/bin/{name}"))),
        };
        Some(path.into())
    }

    fn entry(text: &str, langs: &[&str]) -> Option<DesktopEntry> {
        let langs: Vec<String> = langs.iter().map(|l| (*l).to_owned()).collect();
        parse_with(
            "x",
            Path::new("/usr/share/applications/x.desktop"),
            text,
            &langs,
            &find,
        )
    }

    fn app(lines: &str) -> Option<DesktopEntry> {
        entry(
            &format!("[Desktop Entry]\nType=Application\nName=X\n{lines}\n"),
            &[],
        )
    }

    #[test]
    fn a_whole_entry() {
        let chrome = entry(CHROME, &["pt-BR"]).unwrap();
        assert_eq!(chrome.name, "Google Chrome (BR)");
        assert_eq!(
            chrome.program.as_deref(),
            Some(Path::new("/opt/google/chrome/google-chrome"))
        );
        assert!(chrome.bare && !chrome.no_display);
        assert_eq!(chrome.id, "x");
        assert_eq!(chrome.file, Path::new("/usr/share/applications/x.desktop"));
    }

    #[test]
    fn not_an_app() {
        for line in ["Hidden=true", "Terminal=true", "Type=Link"] {
            let text = format!("[Desktop Entry]\n{line}\nType=Application\nName=X\nExec=x\n");
            assert_eq!(entry(&text, &[]), None, "{line}");
        }
        for text in [
            "",
            "Type=Application\nName=X\n",
            "[Desktop Action x]\nType=Application\n",
        ] {
            assert_eq!(entry(text, &[]), None, "{text}");
        }
        assert!(app("NoDisplay=true\nExec=x").unwrap().no_display);
    }

    #[test]
    fn exec_program() {
        let cases: &[(&str, Option<&str>, bool)] = &[
            ("nautilus --new-window %U", Some("/usr/bin/nautilus"), false),
            ("/usr/bin/gedit %U", Some("/usr/bin/gedit"), true),
            ("gedit", Some("/usr/bin/gedit"), true),
            (
                "libreoffice --writer %U",
                Some("/usr/lib/libreoffice/program/soffice"),
                false,
            ),
            (
                "env GDK_BACKEND=x11 LANG=C gedit %F",
                Some("/usr/bin/gedit"),
                true,
            ),
            ("/usr/bin/env -u X A=B gedit", Some("/usr/bin/gedit"), true),
            (
                "\"/opt/My \\\\$App/run me\" %f",
                Some("/usr/bin/run me"),
                true,
            ),
            ("\"gedit\" \"a b\"", Some("/usr/bin/gedit"), false),
            // They say nothing about the app, before or after links.
            ("env X=/y /snap/bin/firefox %u", None, true),
            (
                "/usr/bin/flatpak run --command=x org.x @@u %u @@",
                None,
                false,
            ),
            ("sh -c \"exec gedit\"", None, false),
            ("python3 /usr/share/x/main.py", None, false),
            ("x-www", None, true),
            ("electron33 /usr/lib/x/app.asar %U", None, false),
            ("gapplication launch org.x", None, false),
            ("gone %U", None, true),
            ("env", None, true),
            ("", None, true),
        ];
        for (exec, program, bare) in cases {
            let e = app(&format!("Exec={exec}")).unwrap();
            assert_eq!(e.program.as_deref(), program.map(Path::new), "{exec}");
            assert_eq!(e.bare, *bare, "{exec}");
        }
        assert_eq!(app("X=").unwrap().program, None, "no Exec");
    }

    #[test]
    fn localized_name() {
        let text = "[Desktop Entry]\nType=Application\nName = Files\nName[pt]=Ficheiros\nName[pt_BR]=Arquivos\nName[de]=Dateien\nName[fr]=\nExec=gone\n";
        for (langs, name) in [
            (&["pt-BR"][..], "Arquivos"),
            (&["pt-PT"], "Ficheiros"),
            (&["de-AT"], "Dateien"),
            (&["ja-JP"], "Files"),
            (&["ja-JP", "de"], "Dateien"),
            // The plain name is English: German does not come before it.
            (&["en-US", "de"], "Files"),
            (&["fr"], "Files"),
            (&[], "Files"),
        ] {
            assert_eq!(entry(text, langs).unwrap().name, name, "{langs:?}");
        }
        // No name at all: the program, else the id.
        let nameless = |exec: &str| {
            entry(
                &format!("[Desktop Entry]\nType=Application\nExec={exec}\n"),
                &[],
            )
            .unwrap()
        };
        assert_eq!(nameless("gedit").name, "gedit");
        assert_eq!(nameless("flatpak").name, "x");
        assert_eq!(
            app("X=1\nName=Y").unwrap().name,
            "X",
            "the first one counts"
        );
    }

    #[test]
    fn escapes_in_values() {
        assert_eq!(unescape(r"a\sb\\c\qd\"), r"a b\c\qd\");
        assert_eq!(unescape(r"\n\t\r"), "\n\t\r");
    }
}
