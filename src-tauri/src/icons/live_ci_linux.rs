//! SPEC-0032 AC-13, the icon theme of a real GTK. GTK works only on the thread
//! that started it, so this runs in a process of its own.

use std::path::PathBuf;

use super::*;
use crate::test_child;

const CHILD: &str = "icons::render::live_ci::theme_child";
const NAME: &str = "breathbar-live-test";

/// No test of its own: `a_name_of_the_theme` starts it.
#[test]
#[ignore = "real computer: CI"]
fn theme_child() {
    let Some(folder) = test_child::mode() else {
        return;
    };
    let desktop = PathBuf::from(folder).join("app.desktop");
    let write = |icon: &str| {
        std::fs::write(&desktop, format!("[Desktop Entry]\nIcon={icon}\n")).expect("a file");
    };
    write(NAME);
    assert_eq!(png(&desktop), None, "before GTK started");
    gtk::init().expect("a display");
    // Twice: the folders of Flatpak are added once.
    for _ in 0..2 {
        let bytes = png(&desktop).expect("an icon of the theme");
        assert_eq!(&bytes[16..24], &[0, 0, 0, 40, 0, 0, 0, 40], "40 by 40");
    }
    write("no-such-icon-of-breathbar");
    assert_eq!(png(&desktop), None);
}

#[test]
#[ignore = "real computer: CI"]
fn a_name_of_the_theme() {
    let id = std::process::id();
    let data = std::env::temp_dir().join(format!("breathbar-theme-{id}"));
    let icons = data.join("flatpak/exports/share/icons");
    std::fs::create_dir_all(&icons).expect("a folder");
    let ours = concat!(env!("CARGO_MANIFEST_DIR"), "/icons/128x128.png");
    std::fs::copy(ours, icons.join(format!("{NAME}.png"))).expect("a copy");
    let mut child = test_child::command(CHILD, &data.to_string_lossy());
    let done = child.env("XDG_DATA_HOME", &data).output();
    let _ = std::fs::remove_dir_all(&data);
    let done = done.expect("a child");
    println!("{}", String::from_utf8_lossy(&done.stdout));
    eprintln!("{}", String::from_utf8_lossy(&done.stderr));
    assert!(done.status.success());
}
