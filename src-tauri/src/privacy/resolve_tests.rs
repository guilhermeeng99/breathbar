//! SPEC-0034 §3.5: a link is followed by its text, and what is outside is never
//! looked at. The disk is a list here.

use super::*;

/// Resolves `path` on a disk that has only `links` and real folders, and says
/// which places were looked at.
fn follow(
    style: Style,
    roots: &[&str],
    links: &[(&str, &str)],
    path: &str,
) -> (Option<String>, Vec<String>) {
    let roots: Vec<&Path> = roots.iter().map(Path::new).collect();
    let mut seen = Vec::new();
    let real = resolve(style, &roots, Path::new(path), |at| {
        let at = at.to_str().unwrap();
        seen.push(at.to_owned());
        if at.ends_with("missing") {
            return None;
        }
        let link = links.iter().find(|(name, _)| *name == at);
        Some(link.map_or(Look::Itself, |(_, target)| Look::Link(target.into())))
    });
    let real = real.map(|p| p.to_str().unwrap().to_owned());
    (real, seen)
}

const HOME: &[&str] = &["/home/ana"];

fn linux(links: &[(&str, &str)], path: &str) -> Option<String> {
    follow(Style::Linux, HOME, links, path).0
}

fn found(path: &str) -> Option<String> {
    Some(path.to_owned())
}

/// The folder of another computer is not even looked at: that would mount it, or
/// wait for a server that is off.
#[test]
fn a_link_that_leads_out_is_not_followed() {
    let docs = "/home/ana/Documents";
    for target in [
        "/mnt/nas/Documents",
        "/",
        "/home/anabela/x",
        "../../mnt/nas",
        "/home/ana/../../mnt/nas",
    ] {
        let (real, seen) = follow(Style::Linux, HOME, &[(docs, target)], docs);
        assert_eq!(real, None, "{target}");
        assert_eq!(seen, [docs], "{target}");
    }
    // Through a second link, and one that is not the last name.
    let links = [
        (docs, "Files/docs"),
        ("/home/ana/Files", "/run/user/1000/gvfs/x"),
    ];
    let (real, seen) = follow(Style::Linux, HOME, &links, docs);
    assert_eq!(real, None);
    assert_eq!(seen, [docs, "/home/ana/Files"]);
    // A folder that is outside by its name.
    let (real, seen) = follow(Style::Linux, HOME, &[], "/mnt/nas/Documents");
    assert_eq!((real, seen.len()), (None, 0));
    assert_eq!(linux(&[], "Documents"), None, "not absolute");
}

#[test]
fn links_inside_are_followed() {
    let docs = "/home/ana/Documents";
    assert_eq!(linux(&[], docs), found(docs));
    assert_eq!(linux(&[], "/home/ana/"), found("/home/ana"));
    for target in [
        "Files/docs",
        "./Files//docs/",
        "Files/x/../docs",
        "/home/ana/Files/docs",
        "../ana/Files/docs",
    ] {
        let real = linux(&[(docs, target)], docs);
        // `..` above the home could be a place that nobody may look at.
        let want = (!target.starts_with("..")).then(|| "/home/ana/Files/docs".to_owned());
        assert_eq!(real, want, "{target}");
    }
    let links = [
        ("/home/ana/a", "b/c"),
        ("/home/ana/b", "/home/ana/d"),
        ("/home/ana/d/c", "../e"),
    ];
    assert_eq!(linux(&links, "/home/ana/a/f"), found("/home/ana/e/f"));
    assert_eq!(linux(&[(docs, "missing")], docs), None);
    // For ever.
    assert_eq!(linux(&[("/home/ana/a", "a")], "/home/ana/a"), None);
}

/// Fedora Atomic: `$HOME` is `/home/ana`, and `/home` is a link to `var/home`.
#[test]
fn both_names_of_the_home_are_known() {
    let roots = ["/var/home/ana", "/home/ana"];
    let links = [("/var/home/ana/Documents", "/home/ana/Files")];
    let real = |path: &str| follow(Style::Linux, &roots, &links, path).0;
    assert_eq!(real("/home/ana/Music"), found("/var/home/ana/Music"));
    assert_eq!(real("/home/ana/Documents"), found("/var/home/ana/Files"));
}

#[test]
fn windows_links_stay_on_the_drive() {
    let docs = r"C:\Users\ana\Documents";
    let follow = |target: &str| follow(Style::Windows, &[r"C:\"], &[(docs, target)], docs);
    for target in [
        r"D:\Files",
        r"\\?\D:\Files",
        r"\\nas\docs",
        r"\\?\UNC\nas\docs",
        r"\\?\Volume{26a21bda-a627-11d7-9931-806e6f6e6963}\",
        r"D:Files",
        r"Files:stream",
        r"..\..\..\Files",
    ] {
        let (real, seen) = follow(target);
        assert_eq!(real, None, "{target}");
        let up_to_the_link = [r"C:\Users", r"C:\Users\ana", docs];
        assert_eq!(seen, up_to_the_link, "{target}");
    }
    for target in [r"C:\Files", r"\\?\C:\Files", "c:/Files", r"..\..\Files"] {
        assert_eq!(follow(target).0, found(r"C:\Files"), "{target}");
    }
}

/// A variable of the cloud may be empty or wrong. That must not hide the home.
#[test]
fn clouds_hold_only_what_is_in_them() {
    let home = Path::new(r"C:\Users\ana");
    let hold = |named: &[&str], path: &str| {
        let named = named.iter().map(PathBuf::from);
        Clouds::new(named, home).hold(Path::new(path))
    };
    let cloud = [r"C:\Users\ana\OneDrive"];
    for inside in [
        r"C:\Users\ana\OneDrive\Desktop",
        r"c:\users\ANA\onedrive\x\y",
    ] {
        assert!(hold(&cloud, inside), "{inside}");
    }
    for outside in [
        r"C:\Users\ana\OneDrive",
        r"C:\Users\ana\OneDrive2\x",
        r"C:\Users\ana\Files",
    ] {
        assert!(!hold(&cloud, outside), "{outside}");
    }
    for wrong in ["", r"C:\", r"C:\Users", r"C:\Users\ana", "OneDrive"] {
        for place in [r"C:\Users", r"C:\Users\ana", r"C:\Users\ana\Files"] {
            assert!(!hold(&[wrong], place), "{wrong:?} hides {place}");
        }
        assert!(hold(&[wrong, cloud[0]], r"C:\Users\ana\OneDrive\x"));
    }
}

/// No place is given for it: `Bases::with_downloads` and the list of closed
/// folders go by the name then.
#[cfg(unix)]
#[test]
fn a_name_in_another_encoding_has_no_place() {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::OsStr::from_bytes(b"/home/ana/T\xe9l\xe9chargements");
    let home = Path::new(HOME[0]);
    let real = resolve(Style::Linux, &[home], Path::new(name), |_| {
        Some(Look::Itself)
    });
    assert_eq!(real, None);
}
