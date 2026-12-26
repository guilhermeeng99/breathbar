//! AC-6 on Windows: programs that looked like a part of another one.

use super::*;

/// The first copy has no window, so it came into the row of the starter, and the
/// second one followed it there.
#[test]
fn a_program_that_starts_itself_again_leaves_its_starter() {
    let galaxy = r"C:\Program Files (x86)\GOG Galaxy";
    let vbox = r"C:\Program Files\Oracle\VirtualBox";
    let novel = format!(r"{galaxy}\Games\Novel");
    for (starter, first, second) in [
        (
            format!(r"{galaxy}\GalaxyClient.exe"),
            format!(r"{novel}\Novel.exe"),
            format!(r"{novel}\lib\windows-x86_64\Novel.exe"),
        ),
        (
            format!(r"{vbox}\VBoxSVC.exe"),
            format!(r"{vbox}\VirtualBoxVM.exe"),
            format!(r"{vbox}\VirtualBoxVM.exe"),
        ),
    ] {
        let mut desk = Desk::new();
        desk.add(1, EXPLORER_PID, &starter);
        desk.add(2, 1, &first);
        desk.add(3, 2, &second).window();
        assert_ne!(desk.key(2), desk.key(1), "{second}");
        assert_eq!(desk.row(3), desk.row(2), "{second}");
        assert_eq!(desk.key(3), format!("exe:{}", first.to_lowercase()));
    }
}

/// Two programs in one runtime are never one row (§3.2).
#[test]
fn programs_of_a_shared_runtime() {
    let javaw = r"C:\Program Files\Java\jre\bin\javaw.exe";
    let hotkey = r"C:\Program Files\AutoHotkey\v2\AutoHotkey64.exe";
    for runtime in [javaw, hotkey] {
        let key = format!(
            "exe:{}",
            Folders::new("", None, &[]).stable(&runtime.to_lowercase())
        );
        let mut desk = Desk::new();
        desk.add(1, EXPLORER_PID, runtime).window();
        // One alone keeps its key, so that a muted app stays muted.
        assert_eq!(
            (desk.key(1), desk.row(1).name),
            (key.clone(), "A Name".into())
        );
        desk.add(2, EXPLORER_PID, runtime);
        desk.add(3, 2, runtime);
        let path = key.trim_start_matches("exe:");
        assert_eq!(desk.key(1), format!("exe:1:{path}"));
        assert_eq!(desk.row(2).name, "A Name (2)");
        assert_eq!(desk.row(3), desk.row(2));
    }
}

/// Scoop's starters lie side by side, whatever program each of them starts.
#[test]
fn starters_of_a_package_manager() {
    let shims = r"C:\Users\Ana\scoop\shims";
    let mut desk = Desk::new();
    desk.add(1, EXPLORER_PID, TERMINAL).window();
    desk.add(2, 1, &format!(r"{shims}\pwsh.exe"));
    desk.add(3, 2, r"C:\Users\Ana\scoop\apps\pwsh\current\pwsh.exe");
    desk.add(4, 3, &format!(r"{shims}\node.exe"));
    desk.add(5, 3, &format!(r"{shims}\redis-server.exe"));
    let row = |name: &str| own_row(&format!(r"exe:{}\{name}.exe", shims.to_lowercase()), name);
    assert_eq!(desk.row(4), row("node"));
    assert_eq!(desk.row(5), row("redis-server"));
}

/// Git and MSYS2 have the tools of a whole Unix in one folder. The editor in a
/// shell is no part of the shell.
#[test]
fn tools_of_git() {
    let git = r"C:\Program Files\Git";
    let mut desk = Desk::new();
    desk.add(1, EXPLORER_PID, TERMINAL).window();
    // The first one only starts the second one.
    desk.add(2, 1, &format!(r"{git}\bin\bash.exe"));
    desk.add(3, 2, &format!(r"{git}\usr\bin\bash.exe"));
    desk.add(4, 3, &format!(r"{git}\usr\bin\vim.exe"));
    desk.add(5, 3, r"C:\cygwin64\bin\ssh.exe");
    desk.add(6, 5, r"C:\cygwin64\bin\less.exe");
    let row = |path: &str, name| own_row(&format!("exe:{path}").to_lowercase(), name);
    let bash = row(&format!(r"{git}\bin\bash.exe"), "bash");
    assert_eq!((desk.row(2), desk.row(3)), (bash.clone(), bash));
    let vim = row(&format!(r"{git}\usr\bin\vim.exe"), "vim");
    assert_eq!(desk.row(4), vim);
    assert_eq!(desk.row(6), row(r"C:\cygwin64\bin\less.exe", "less"));
}
