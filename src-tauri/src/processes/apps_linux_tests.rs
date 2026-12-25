//! AC-6: entries by program and by unit; the index on a real folder.

use super::*;

fn entry(id: &str, program: Option<&str>, bare: bool) -> DesktopEntry {
    DesktopEntry {
        id: id.into(),
        file: format!("/usr/share/applications/{id}.desktop").into(),
        name: id.into(),
        program: program.map(PathBuf::from),
        bare,
        no_display: false,
    }
}

fn apps(entries: Vec<DesktopEntry>) -> Apps {
    Apps::new(entries, &Folders::new(Some("/home/u".into())))
}

fn found<'a>(apps: &'a Apps, path: &str) -> Option<(&'a str, bool)> {
    let found = apps.by_program(path)?;
    Some((&found.entry.id, found.exact))
}

#[test]
fn bare_entry_wins() {
    let chrome = "/opt/google/chrome/google-chrome";
    let office = "/usr/lib/libreoffice/program/soffice";
    let mut hidden = entry("a-hidden", Some(office), true);
    hidden.no_display = true;
    let apps = apps(vec![
        // A web app of Chrome, first by id.
        entry("chrome-abc-Default", Some(chrome), false),
        entry("google-chrome", Some(chrome), true),
        entry("libreoffice-calc", Some(office), false),
        entry("libreoffice-startcenter", Some(office), true),
        hidden,
        entry("two", Some("/usr/bin/x"), false),
        entry("one", Some("/usr/bin/x"), false),
    ]);
    assert_eq!(found(&apps, chrome), Some(("google-chrome", true)));
    assert_eq!(
        found(&apps, office),
        Some(("libreoffice-startcenter", true))
    );
    assert_eq!(found(&apps, "/usr/bin/x"), Some(("one", true)), "by id");
}

#[test]
fn the_nearest_folder_wins() {
    let apps = apps(vec![
        entry("suite", Some("/opt/suite/suite"), true),
        entry("part", Some("/opt/suite/part/bin/part"), true),
        entry("tool", Some("/usr/bin/tool"), true),
    ]);
    for (path, want) in [
        ("/opt/suite/suite", Some(("suite", true))),
        ("/opt/suite/suite.bin", Some(("suite", true))),
        ("/opt/suite/helper", Some(("suite", false))),
        ("/opt/suite/other/suite", Some(("suite", false))),
        ("/opt/suite/part/lib/x", Some(("part", false))),
        ("/opt/suites/x", None),
        ("/usr/bin/tool", Some(("tool", true))),
        ("/usr/bin/other", None),
        ("", None),
    ] {
        assert_eq!(found(&apps, path), want, "{path}");
    }
}

#[test]
fn by_unit() {
    let apps = apps(vec![
        entry("org.mozilla.firefox", None, true),
        entry("firefox_firefox", None, true),
        entry("code_url-handler", None, true),
        entry("code_editor", None, true),
    ]);
    let id = |cgroup: Option<&'static str>, path: Option<&'static str>| {
        let (entry, unit) = apps.by_unit(cgroup, path)?;
        Some((entry.id.as_str(), unit))
    };
    let unit = "/user.slice/app.slice/app-flatpak-org.mozilla.firefox-42.scope";
    assert_eq!(
        id(Some(unit), None),
        Some(("org.mozilla.firefox", Unit::Cgroup(unit)))
    );
    let below = "/user.slice/app.slice/app-flatpak-org.mozilla.firefox-42.scope/inner";
    assert_eq!(
        id(Some(below), None),
        Some(("org.mozilla.firefox", Unit::Cgroup(unit)))
    );
    // The path of a snap, when the unit does not say it.
    let path = "/snap/firefox/4793/usr/lib/firefox/firefox";
    let snap = Unit::Snap("/snap/firefox");
    assert_eq!(id(None, Some(path)), Some(("firefox_firefox", snap)));
    assert_eq!(
        id(Some("/session-2.scope"), Some(path)),
        Some(("firefox_firefox", snap))
    );
    let code = Some(("code_editor", Unit::Snap("/snap/code")));
    assert_eq!(id(None, Some("/snap/code/1/code")), code, "no code_code");
    // An id without an entry counts for nothing.
    assert_eq!(id(Some("/app.slice/app-org.other-42.scope"), None), None);
    assert_eq!(id(None, Some("/snap/other/1/x")), None);
    assert_eq!(id(None, Some("/usr/bin/x")), None);
    assert_eq!(id(None, None), None);
}

#[test]
fn folders_of_the_session() {
    let get = |vars: &'static [(&str, &str)]| {
        move |name: &str| {
            let found = vars.iter().find(|(n, _)| *n == name);
            found.map(|(_, v)| (*v).to_owned())
        }
    };
    let text = |roots: Vec<PathBuf>| -> Vec<String> {
        let roots = roots.iter().map(|r| r.to_str().unwrap().to_owned());
        roots.collect()
    };
    let flatpak = "/var/lib/flatpak/exports/share/applications";
    let snap = "/var/lib/snapd/desktop/applications";
    assert_eq!(
        text(roots(get(&[("XDG_DATA_DIRS", "")]), Some("/home/u"))),
        [
            "/home/u/.local/share/applications",
            "/usr/local/share/applications",
            "/usr/share/applications",
            "/home/u/.local/share/flatpak/exports/share/applications",
            flatpak,
            snap,
        ]
    );
    let vars = &[
        ("XDG_DATA_HOME", "/data"),
        (
            "XDG_DATA_DIRS",
            "/usr/share/:relative::/var/lib/flatpak/exports/share",
        ),
    ];
    assert_eq!(
        text(roots(get(vars), None)),
        [
            "/data/applications",
            "/usr/share/applications",
            flatpak,
            snap
        ]
    );
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bb-apps-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(file: &Path, name: &str, extra: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let text = format!("[Desktop Entry]\nType=Application\nName={name}\n{extra}\n");
    std::fs::write(file, text).unwrap();
}

#[test]
fn reads_folders_again_when_they_change() {
    let temp = temp_dir("changes");
    let (own, system) = (temp.join("own"), temp.join("system"));
    write(&system.join("a.desktop"), "A", "");
    write(&system.join("kde/b.desktop"), "B", "");
    write(&system.join("hidden.desktop"), "Hidden", "");
    write(&system.join("not-an-entry.txt"), "Text", "");
    write(&own.join("a.desktop"), "Own A", "");
    write(&own.join("hidden.desktop"), "Hidden", "Hidden=true");
    std::fs::write(own.join("large.desktop"), vec![b' '; MAX_FILE as usize + 1]).unwrap();
    let missing = temp.join("missing");
    let roots = vec![own.clone(), missing, system.clone()];
    let mut folders = AppFolders::new(roots, Vec::new(), Folders::new(None));
    let names = |apps: &Apps| {
        let mut names: Vec<(String, String)> = apps
            .entries
            .iter()
            .map(|e| (e.id.clone(), e.name.clone()))
            .collect();
        names.sort();
        names
    };
    let pair = |id: &str, name: &str| (id.to_owned(), name.to_owned());
    // The own folder comes first, also to hide an entry of the system.
    let before = [pair("a", "Own A"), pair("kde-b", "B")];
    assert_eq!(names(folders.current()), before);
    assert_eq!(names(folders.current()), before);

    // The clock of a file system may tick only every 16 ms.
    std::thread::sleep(std::time::Duration::from_millis(50));
    write(&system.join("kde/c.desktop"), "C", "");
    let after = [pair("a", "Own A"), pair("kde-b", "B"), pair("kde-c", "C")];
    assert_eq!(names(folders.current()), after);
    std::fs::remove_dir_all(&temp).unwrap();
}

/// Flatpak's folder holds links to files; a linked folder could lead anywhere.
#[cfg(unix)]
#[test]
fn follows_links_to_files_only() {
    let temp = temp_dir("links");
    let (root, other) = (temp.join("root"), temp.join("other"));
    write(&other.join("linked.desktop"), "Linked", "");
    std::fs::create_dir(&root).unwrap();
    let link = |target: PathBuf, name: &str| {
        std::os::unix::fs::symlink(target, root.join(name)).unwrap();
    };
    link(other.join("linked.desktop"), "linked.desktop");
    link(other.clone(), "folder");
    link(root.clone(), "loop");
    link(other.join("nothing"), "broken.desktop");
    let mut folders = AppFolders::new(vec![root], Vec::new(), Folders::new(None));
    let ids: Vec<&str> = folders.current().entries.iter().map(|e| &*e.id).collect();
    assert_eq!(ids, ["linked"]);
    std::fs::remove_dir_all(&temp).unwrap();
}
