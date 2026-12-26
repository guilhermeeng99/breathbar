//! SPEC-0034 §3.5: where the folders are, on both systems.

use super::*;

const WIN: &str = r"C:\Users\ana";
const NIX: &str = "/home/ana";

fn windows() -> Bases {
    Bases::layout(Style::Windows, Path::new(WIN))
}

fn linux() -> Bases {
    Bases::layout(Style::Linux, Path::new(NIX))
}

fn path(text: &str) -> Option<PathBuf> {
    Some(text.into())
}

#[test]
fn joins_with_the_separator_of_the_system() {
    let w = windows();
    assert_eq!(w.join(Base::Home, ".npm"), path(r"C:\Users\ana\.npm"));
    assert_eq!(
        w.join(Base::Local, "Google/Chrome/User Data"),
        path(r"C:\Users\ana\AppData\Local\Google\Chrome\User Data")
    );
    assert_eq!(
        w.join(Base::Roaming, "Apple Computer"),
        path(r"C:\Users\ana\AppData\Roaming\Apple Computer")
    );
    assert_eq!(w.join(Base::System, "Windows.old"), path(r"C:\Windows.old"));
    assert_eq!(
        w.join(Base::ProgramData, "x/y"),
        path(r"C:\ProgramData\x\y")
    );
    assert_eq!(w.join(Base::Downloads, ""), path(r"C:\Users\ana\Downloads"));
    assert_eq!(w.join(Base::Cache, "x"), None);
    let l = linux();
    assert_eq!(l.join(Base::Cache, ""), path("/home/ana/.cache"));
    assert_eq!(
        l.join(Base::Data, "Trash"),
        path("/home/ana/.local/share/Trash")
    );
    assert_eq!(l.join(Base::System, "lib/docker"), path("/var/lib/docker"));
    assert_eq!(l.join(Base::Local, "x"), None);
}

/// A folder that holds the home would open, or close, everything in it.
#[test]
fn bases_that_hold_the_home_are_dropped() {
    for holder in ["/home/ana", "/home", "/", "/home/ana/"] {
        let bases = Bases {
            cache: path(holder),
            data: path(holder),
            downloads: path(holder),
            never: vec![holder.into(), "/home/ana/Área de trabalho".into()],
            ..linux()
        }
        .checked()
        .unwrap();
        assert_eq!(
            (bases.cache, bases.data, bases.downloads),
            (None, None, None)
        );
        let mut never: Vec<PathBuf> = vec![
            "/home/ana/Área de trabalho".into(),
            "/home/ana/Desktop".into(),
            "/home/ana/Documents".into(),
        ];
        never.sort();
        assert_eq!(bases.never, never, "{holder}");
    }
    for holder in [r"C:\", r"C:\Users", r"c:\users\ANA"] {
        let bases = Bases {
            local: path(holder),
            roaming: path(holder),
            program_data: path(holder),
            downloads: path(holder),
            never: vec![holder.into()],
            ..windows()
        }
        .checked()
        .unwrap();
        assert_eq!((bases.local, bases.roaming), (None, None), "{holder}");
        assert_eq!((bases.program_data, bases.downloads), (None, None));
        assert!(!bases.never.contains(&holder.into()), "{holder}");
    }
}

/// XDG folders outside the home, and Windows folders on another drive or on a
/// server, give no row.
#[test]
fn bases_elsewhere_are_dropped() {
    let bases = Bases {
        cache: path("/tmp/cache"),
        data: path("/home/ana/data"),
        downloads: path("/mnt/big/Downloads"),
        ..linux()
    };
    let bases = bases.checked().unwrap();
    assert_eq!((bases.cache, bases.downloads), (None, None));
    assert_eq!(bases.data, path("/home/ana/data"));
    let bases = Bases {
        local: path(r"D:\Local"),
        roaming: path(r"\\server\profiles\ana\Roaming"),
        downloads: path(r"C:\Big\Downloads"),
        ..windows()
    };
    let bases = bases.checked().unwrap();
    assert_eq!((bases.local, bases.roaming), (None, None));
    // On the same drive a folder may be anywhere.
    assert_eq!(bases.downloads, path(r"C:\Big\Downloads"));
}

#[test]
fn a_home_that_is_too_wide_is_no_home() {
    for home in ["/", "", "home/ana", "/home/../root"] {
        let bases = Bases::layout(Style::Linux, Path::new(home));
        assert_eq!(bases.checked(), None, "{home:?}");
    }
    for home in [r"C:\", r"C:/", r"\\server\ana\home", r"C:ana"] {
        let bases = Bases::layout(Style::Windows, Path::new(home));
        assert_eq!(bases.checked(), None, "{home:?}");
    }
    assert!(
        Bases::layout(Style::Linux, Path::new("/root"))
            .checked()
            .is_some()
    );
}

/// Only where WSL itself puts a disk: never a folder of the user's choice.
#[test]
fn wsl_folder_shape() {
    let bases = windows();
    let local = r"C:\Users\ana\AppData\Local";
    let store = format!(r"{local}\Packages\CanonicalGroupLimited.Ubuntu_79rhkp1fndgsc\LocalState");
    assert_eq!(bases.wsl_disk(&store), path(&store));
    // The registry has some of them with the long-path prefix.
    let id = format!(r"{local}\wsl\{{5bf8b8fa-8b6c-4b3e-9b5a-6f1c0b0a1f11}}");
    assert_eq!(bases.wsl_disk(&format!(r"\\?\{id}")), path(&id));
    let case = r"c:\users\ANA\appdata\local\PACKAGES\x\localstate";
    assert_eq!(bases.wsl_disk(case), path(case));
    for other in [
        String::new(),
        r"D:\wsl\ubuntu".into(),
        r"C:\Users\ana\Documents\vm".into(),
        r"C:\".into(),
        local.into(),
        format!(r"{local}\wsl"),
        format!(r"{local}\wsl\x\y"),
        format!(r"{local}\Packages\x"),
        format!(r"{local}\Packages\x\LocalCache"),
        // Docker has its own row.
        format!(r"{local}\Docker\wsl\distro"),
        format!(r"{local}\wsl\.."),
        format!(r"{local}\Packages\..\LocalState"),
        r"\\?\UNC\server\share\wsl\x".into(),
        r"\\server\share\wsl\x".into(),
    ] {
        assert_eq!(bases.wsl_disk(&other), None, "{other}");
    }
}

#[test]
fn drives_and_long_path_prefixes() {
    let same = |a: &str, b: &str| same_drive(Path::new(a), Path::new(b));
    assert!(same(r"c:\x", r"C:\Users"));
    assert!(!same(r"D:\x", r"C:\Users"));
    assert!(!same(r"\\server\x", r"\\server\x"), "on no drive");
    assert_eq!(without_verbatim(r"\\?\C:\Users"), Some(r"C:\Users"));
    assert_eq!(without_verbatim(r"C:\Users"), Some(r"C:\Users"));
    assert_eq!(without_verbatim(r"\\?\UNC\server\x"), None);
    assert_eq!(
        without_verbatim(r"\\?\Volume{26a21bda-a627-11d7-9931-806e6f6e6963}\x"),
        None
    );
}

#[test]
fn var_counts_only_on_the_volume_of_the_home() {
    let ext4 = Volume {
        device: 0x802,
        kind: 0xEF53,
        blocks: 1_000_000,
    };
    assert!(same_volume(ext4, ext4));
    let other = Volume {
        device: 0x803,
        ..ext4
    };
    assert!(!same_volume(ext4, other), "ext4 with the same size");
    let btrfs = |device, blocks| Volume {
        device,
        kind: 0x9123_683E,
        blocks,
    };
    assert!(same_volume(btrfs(41, 9), btrfs(42, 9)), "Fedora");
    assert!(!same_volume(btrfs(41, 9), btrfs(42, 8)), "two disks");
    assert!(!same_volume(btrfs(41, 9), Volume { blocks: 9, ..ext4 }));
}

#[test]
fn remote_file_systems_are_refused() {
    for kind in [
        0x6969,
        0x517B,
        0xFE53_4D42,
        0xFF53_4D42,
        0x0102_1997,
        0x6573_5546,
        0x5346_414F,
        0x6B41_4653,
        0x00C3_6400,
        0x0187,
    ] {
        assert!(is_remote(kind), "{kind:#x}");
    }
    // ext4, xfs, btrfs, f2fs, tmpfs, overlay, zfs.
    for kind in [
        0xEF53,
        0x5846_5342,
        0x9123_683E,
        0xF2F5_2010,
        0x0102_1994,
        0x794C_7630,
        0x2FC1_2FC1,
    ] {
        assert!(!is_remote(kind), "{kind:#x}");
    }
}
