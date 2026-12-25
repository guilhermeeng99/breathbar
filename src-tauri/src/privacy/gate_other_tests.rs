//! SPEC-0034 AC-7 and the pure half of AC-9, for both systems on every one.

use std::path::PathBuf;

use super::*;
use crate::privacy::{FdaState, access_context};
use crate::storage_scan::CategoryId;
use crate::storage_scan::catalog::{Root, Unit};
use crate::storage_scan::{catalog_linux, catalog_windows};

const SYSTEMS: [(Style, &str, &[Unit]); 2] = [
    (
        Style::Windows,
        r"C:\Users\Ana Júlia",
        catalog_windows::CATALOG,
    ),
    (Style::Linux, "/home/ana", catalog_linux::CATALOG),
];

fn ctx(home: &str, downloads: bool) -> AccessContext {
    access_context(Path::new(home), FdaState::Granted, downloads, false, None)
}

/// Where the root is, with a made-up folder for the ones that are looked up.
fn example(root: &Root, bases: &Bases) -> PathBuf {
    match root {
        Root::In(base, rel) => bases.join(*base, rel).unwrap(),
        Root::Each(base, parent, child) => bases
            .join(*base, &format!("{parent}/Some one/{child}"))
            .unwrap(),
        Root::WslDisks => bases
            .join(Base::Local, "Packages/Ubuntu_79rhkp1fndgsc/LocalState")
            .unwrap(),
        other => panic!("{other:?} is not of this system"),
    }
}

#[test]
fn catalog_places_are_open() {
    for (style, home, catalog) in SYSTEMS {
        let bases = Bases::layout(style, Path::new(home)).checked().unwrap();
        let mut places = 0;
        for unit in catalog {
            for root in unit.roots {
                places += 1;
                let path = example(root, &bases);
                let open = verdict(&path, &ctx(home, true), &bases);
                assert_eq!(open, Gate::Open, "{path:?}");
                // Only Downloads waits for its switch.
                let expected = if unit.category == CategoryId::Downloads {
                    Gate::Blocked(BlockReason::DownloadsNotAllowed)
                } else {
                    Gate::Open
                };
                let closed = verdict(&path, &ctx(home, false), &bases);
                assert_eq!(closed, expected, "{path:?}");
                // `Each` first lists the folder that the others are in.
                if let Root::Each(base, parent, _) = root {
                    let parent = bases.join(*base, parent).unwrap();
                    let open = verdict(&parent, &ctx(home, false), &bases);
                    assert_eq!(open, Gate::Open, "{parent:?}");
                }
            }
        }
        assert!(places > 20, "{style:?}: {places}");
        let search = catalog
            .iter()
            .find(|u| u.category == CategoryId::NodeModules);
        assert!(search.is_some_and(|u| u.roots.is_empty()));
    }
}

/// Every place outside the user's folders is in a catalog: the list of the gate
/// opens nothing that no row needs.
#[test]
fn no_place_without_a_row() {
    for (style, home, catalog) in SYSTEMS {
        let bases = Bases::layout(style, Path::new(home)).checked().unwrap();
        let places = match style {
            Style::Windows => WINDOWS_PLACES,
            Style::Linux => LINUX_PLACES,
        };
        for (base, rel) in places {
            let used = catalog.iter().flat_map(|u| u.roots).any(|r| match r {
                Root::In(b, x) | Root::Each(b, x, _) => (b, x) == (base, rel),
                _ => false,
            });
            assert!(used, "{base:?} {rel}: {:?}", bases.join(*base, rel));
        }
    }
}

/// With no switch that could open it, it is one of the user's own folders. The
/// search of `node_modules` would list it otherwise.
#[test]
fn downloads_without_a_known_place_are_closed() {
    for (style, home, name) in [
        (Style::Windows, r"C:\Users\ana", r"C:\Users\ana\Baixados"),
        (Style::Linux, "/home/ana", "/home/ana/Baixados"),
    ] {
        let place = style.join(Path::new(name), "app/node_modules");
        let verdicts = |real: Option<&str>| {
            let bases = Bases::layout(style, Path::new(home));
            let bases = bases.with_downloads(name.into(), real.map(PathBuf::from));
            let bases = bases.checked().unwrap();
            [true, false].map(|switch| verdict(&place, &ctx(home, switch), &bases))
        };
        let blocked = Gate::Blocked(BlockReason::DownloadsNotAllowed);
        assert_eq!(verdicts(Some(name)), [Gate::Open, blocked], "{name}");
        assert_eq!(verdicts(None), [Gate::Skip, Gate::Skip], "{name}");
    }
}

#[test]
fn refused_places() {
    let windows = [
        "",
        "relative",
        r"Users\Ana Júlia\AppData",
        r"C:",
        r"C:\",
        r"C:\Windows",
        r"C:\Windows\SoftwareDistribution",
        r"C:\Windows\System32",
        r"C:\ProgramData",
        r"C:\ProgramData\Microsoft",
        r"C:\Users",
        r"C:\Users\Other",
        r"C:\Users\Ana Júlia Maria",
        r"C:\Users\Ana Júlia\Desktop",
        r"C:\Users\Ana Júlia\Documents",
        r"c:\users\Ana Júlia\DOCUMENTS\x",
        r"C:\Users\Ana Júlia\Pictures",
        r"C:\Users\Ana Júlia\Music",
        r"C:\Users\Ana Júlia\Videos",
        r"C:\Users\Ana Júlia\OneDrive",
        r"C:\Users\Ana Júlia\onedrive - Contoso\code",
        r"C:\Users\Ana Júlia\AppData\..\Documents",
        r"C:\Users\Ana Júlia\.\AppData",
        "C:/Users/Ana Júlia/AppData/../Documents",
        r"C:\Users\Ana Júlia\AppData:stream",
        r"D:\Users\Ana Júlia\AppData",
        r"D:\Windows.old",
        r"\\server\share\AppData",
        r"\\?\C:\Users\Ana Júlia\AppData",
        "/home/ana",
    ];
    let linux = [
        "",
        "relative",
        "home/ana/.cache",
        "/",
        "/etc",
        "/var",
        "/var/lib",
        "/var/log",
        "/var/lib/dockerx",
        "/home",
        "/home/other",
        "/home/anabel",
        "/home/ana/Desktop",
        "/home/ana/Documents/code",
        "/home/ana/Pictures",
        "/home/ana/Music",
        "/home/ana/Videos",
        "/home/ana/Public",
        "/home/ana/Templates",
        "/home/ana/.cache/../Documents",
        "/home/ana/./.cache",
        "/media/ana/disk",
        "/mnt",
        "/proc",
    ];
    for (style, home, _) in SYSTEMS {
        let bases = Bases::layout(style, Path::new(home)).checked().unwrap();
        let paths = match style {
            Style::Windows => &windows[..],
            Style::Linux => &linux[..],
        };
        for path in paths {
            let got = verdict(Path::new(path), &ctx(home, true), &bases);
            assert_eq!(got, Gate::Skip, "{style:?} {path:?}");
        }
    }
}

/// Linux tells `documents` from `Documents`, and names of the user's language
/// come from the system.
#[test]
fn names_follow_the_system() {
    let home = "/home/ana";
    let mut bases = Bases::layout(Style::Linux, Path::new(home));
    bases.downloads = Some("/home/ana/Transferências".into());
    bases.never = vec!["/home/ana/Área de trabalho".into()];
    let bases = bases.checked().unwrap();
    let at = |path: &str| verdict(Path::new(path), &ctx(home, false), &bases);
    assert_eq!(at("/home/ana/documents"), Gate::Open);
    assert_eq!(at("/home/ana/Área de trabalho/x"), Gate::Skip);
    let blocked = Gate::Blocked(BlockReason::DownloadsNotAllowed);
    assert_eq!(at("/home/ana/Transferências/x"), blocked);
    // Also when the system gives another name, these two stay closed.
    assert_eq!(at("/home/ana/Documents"), Gate::Skip);
}

/// The user's own folders stay closed, whatever the switches say, also through
/// the functions that the scanner calls.
#[test]
fn refuses_by_default() {
    let (home, sep) = match Style::HOST {
        Style::Windows => (r"C:\Users\u", '\\'),
        Style::Linux => ("/home/u", '/'),
    };
    let below = |rel: &str| format!("{home}{sep}{}", rel.replace('/', &sep.to_string()));
    let ctx = ctx(home, true);
    let paths = [below("Documents"), below("../x"), "/etc".into()];
    for path in paths.iter().map(String::as_str).chain(["relative", ""]) {
        let path = Path::new(path);
        assert_eq!(gate(path, &ctx), Gate::Skip, "{path:?}");
        assert_eq!(search_gate(path, &ctx), Gate::Skip, "{path:?}");
        assert!(!inside(path, &ctx), "{path:?}");
    }
    // The search leaves Downloads to its own row, even with the switch on.
    let downloads = below("Downloads/code");
    assert_eq!(gate(Path::new(&downloads), &ctx), Gate::Open);
    assert_eq!(search_gate(Path::new(&downloads), &ctx), Gate::Skip);
    assert!(inside(Path::new(&downloads), &ctx));
    assert_eq!(search_gate(Path::new(&below("code")), &ctx), Gate::Open);
    assert_eq!(gate(Path::new(home), &ctx), Gate::Open);
}

/// A fixture home never opens the computer's own system folders.
#[test]
fn fixture_homes_have_no_system_places() {
    let home = Path::new(if Style::HOST == Style::Windows {
        r"C:\Users\nobody-bb"
    } else {
        "/home/nobody-bb"
    });
    let bases = Bases::of(home);
    assert_eq!((&bases.system, &bases.program_data), (&None, &None));
    let ctx = ctx(home.to_str().unwrap(), true);
    for path in ["/var/lib/docker", r"C:\Windows.old"] {
        assert_eq!(gate(Path::new(path), &ctx), Gate::Skip);
    }
}

#[test]
fn only_docker_is_reported() {
    let ctx = ctx("/home/ana", false);
    let docker = Path::new("/var/lib/docker");
    let journal = Path::new("/var/log/journal");
    let system = Some(BlockReason::System);
    for code in [1, 13] {
        assert!(!root_is_absent(code, docker));
        assert_eq!(classify_root_errno(code, docker, &ctx), system);
        assert!(root_is_absent(code, journal));
        assert_eq!(classify_root_errno(code, journal, &ctx), None);
        let inside = Path::new("/var/lib/docker/overlay2");
        assert!(root_is_absent(code, inside));
    }
    // Missing, a file, a link, another mount: no Docker here.
    for code in [2, 20, 40, 18] {
        assert!(root_is_absent(code, docker));
        assert_eq!(classify_root_errno(code, docker, &ctx), None);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn permission_codes_are_those_of_the_system() {
    assert_eq!(NO_PERMISSION, [libc::EPERM, libc::EACCES]);
}
