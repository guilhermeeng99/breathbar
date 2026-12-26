//! AC-6 and AC-7 on Windows.

use super::*;
use crate::processes::place::SELF_KEY;

#[path = "classify_windows_split_tests.rs"]
mod split;

const EXPLORER_PID: i32 = 100;
const ME: i32 = 9000;

/// The processes of one user, started in the order they are added.
struct Desk(Vec<WindowsProc>);

impl Desk {
    fn new() -> Self {
        let mut desk = Self(Vec::new());
        desk.add(EXPLORER_PID, 4, r"C:\Windows\explorer.exe")
            .window();
        desk
    }

    fn add(&mut self, pid: i32, ppid: i32, path: &str) -> &mut Self {
        let start = 1000 + self.0.len() as u64;
        self.0.push(WindowsProc {
            facts: Facts {
                pid,
                ppid: Some(ppid),
                start,
                ours: true,
                window: false,
                name: file_name(path, '\\').to_owned(),
                path: Some(path.to_owned()),
            },
            app_id: None,
        });
        self
    }

    fn last(&mut self) -> &mut WindowsProc {
        self.0.last_mut().unwrap()
    }

    /// The last one has a window.
    fn window(&mut self) -> &mut Self {
        self.last().facts.window = true;
        self
    }

    fn places(&self) -> HashMap<i32, Place> {
        let folders = Folders::new(r"C:\Windows", Some(r"C:\Users\Ana"), &[]);
        let mut names = |p: &WindowsProc| row_name(None, Some("A Name"), &p.facts);
        places(&self.0, ME, &folders, &mut names)
    }

    fn row(&self, pid: i32) -> Row {
        match self.places().remove(&pid) {
            Some(Place::App(row)) => row,
            other => panic!("{pid}: {other:?}"),
        }
    }

    fn key(&self, pid: i32) -> String {
        self.row(pid).key
    }

    fn is_system(&self, pid: i32) -> bool {
        self.places()[&pid] == Place::System
    }
}

const CHROME: &str = r"C:\Program Files\Google\Chrome\Application\chrome.exe";
const TERMINAL: &str = r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_1.21.3231.0_x64__8wekyb3d8bbwe\WindowsTerminal.exe";
const POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const NODE: &str = r"C:\Program Files\nodejs\node.exe";

#[test]
fn rule_1_not_ours() {
    let mut desk = Desk::new();
    desk.add(1, 4, CHROME).window().last().facts.ours = false;
    assert!(desk.is_system(1));
}

#[test]
fn rule_2_breathbar_with_its_webview() {
    let path = r"C:\Users\Ana\AppData\Local\Breathbar\breathbar.exe";
    let webview = r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\131.0.2903.86\msedgewebview2.exe";
    let mut desk = Desk::new();
    desk.add(ME, EXPLORER_PID, path).window();
    desk.add(1, ME, webview);
    desk.add(2, 1, webview);
    let row = desk.row(ME);
    assert_eq!(
        (row.key.as_str(), row.name.as_str()),
        (SELF_KEY, "Breathbar")
    );
    assert_eq!(row.bundle_path, Some(PathBuf::from(path)));
    assert_eq!((desk.row(1), desk.row(2)), (row.clone(), row));
}

#[test]
fn rule_3_helpers_go_with_the_program_they_work_for() {
    let mut desk = Desk::new();
    desk.add(
        1,
        EXPLORER_PID,
        r"C:\Users\Ana\AppData\Local\Slack\slack.exe",
    )
    .window();
    desk.add(2, 1, r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\131.0.2903.86\msedgewebview2.exe");
    desk.add(3, 2, r"C:\Windows\System32\conhost.exe");
    // Without a program above it: system by name, or its own row.
    desk.add(4, 9999, r"C:\Windows\System32\conhost.exe");
    desk.add(5, 9999, r"C:\Apps\X\crashpad_handler.exe");
    let slack = r"exe:c:\users\ana\appdata\local\slack\slack.exe";
    assert_eq!((desk.key(2), desk.key(3)), (slack.into(), slack.into()));
    assert!(desk.is_system(4));
    assert_eq!(desk.key(5), r"exe:c:\apps\x\crashpad_handler.exe");
}

#[test]
fn rule_4_the_system() {
    let mut desk = Desk::new();
    desk.add(1, 4, r"C:\Windows\System32\RuntimeBroker.exe");
    desk.add(
        2,
        4,
        r"C:\Windows\SystemApps\Shell_cw5n1h2txyewy\Search.exe",
    )
    .window();
    desk.add(3, 4, r"C:\Windows\System32\Unlisted.exe");
    // It has a window, so somebody uses it.
    desk.add(4, EXPLORER_PID, r"C:\Windows\System32\Taskmgr.exe")
        .window();
    // The console tools of a terminal, and the terminal itself.
    desk.add(5, EXPLORER_PID, POWERSHELL);
    desk.add(6, 5, r"C:\Windows\System32\PING.EXE");
    // Its name counts wherever it lies.
    desk.add(
        7,
        4,
        r"C:\ProgramData\Microsoft\Windows Defender\Platform\4.18\MsMpEng.exe",
    );
    for pid in [1, 2, 3, 7] {
        assert!(desk.is_system(pid), "{pid}");
    }
    assert_eq!(desk.key(EXPLORER_PID), r"exe:%systemroot%\explorer.exe");
    assert_eq!(desk.key(4), r"exe:%systemroot%\system32\taskmgr.exe");
    let shell = r"%systemroot%\system32\windowspowershell\v1.0\powershell.exe";
    // `v1.0` looks like a version, and the key says so on every computer.
    assert_eq!(desk.key(5), format!("exe:{}", shell.replace(r"\v1.0", "")));
    assert_eq!(desk.key(6), r"own:exe:%systemroot%\system32\ping.exe");
}

#[test]
fn rule_5_the_install_folder() {
    let mut desk = Desk::new();
    desk.add(1, EXPLORER_PID, CHROME).window();
    for pid in 2..9 {
        desk.add(pid, 1, CHROME);
    }
    desk.add(
        9,
        2,
        r"C:\Program Files\Google\Chrome\Application\131.0.1.2\elevation.exe",
    );
    let chrome = desk.row(1);
    assert_eq!(
        chrome.key,
        r"exe:c:\program files\google\chrome\application\chrome.exe"
    );
    for pid in 2..10 {
        assert_eq!(desk.row(pid), chrome, "{pid}");
    }
    // LibreOffice: two programs, one app; the window is the second one's.
    desk.add(
        20,
        EXPLORER_PID,
        r"C:\Program Files\LibreOffice\program\soffice.exe",
    );
    desk.add(21, 20, r"C:\Program Files\LibreOffice\program\soffice.bin")
        .window();
    assert_eq!(desk.row(21), desk.row(20));
}

/// Closing the starter must never touch these.
#[test]
fn a_program_with_its_own_window_leaves_its_starter() {
    let office = r"C:\Program Files\Microsoft Office\root\Office16";
    let toolbox = r"C:\Users\Ana\AppData\Local\JetBrains\Toolbox";
    let steam = r"C:\Program Files (x86)\Steam";
    let cases = [
        (
            "Word",
            format!(r"{office}\OUTLOOK.EXE"),
            format!(r"{office}\WINWORD.EXE"),
        ),
        (
            "an IDE",
            format!(r"{toolbox}\bin\jetbrains-toolbox.exe"),
            format!(r"{toolbox}\apps\IDEA-U\ch-0\bin\idea64.exe"),
        ),
        (
            "GOG",
            r"C:\Program Files (x86)\GOG Galaxy\GalaxyClient.exe".into(),
            r"C:\Program Files (x86)\GOG Galaxy\Games\Witcher\witcher.exe".into(),
        ),
        (
            "Steam",
            format!(r"{steam}\steam.exe"),
            format!(r"{steam}\steamapps\common\Portal 2\portal2.exe"),
        ),
    ];
    for (what, starter, program) in cases {
        let mut desk = Desk::new();
        desk.add(1, EXPLORER_PID, &starter).window();
        desk.add(2, 1, &program).window();
        assert_ne!(desk.key(2), desk.key(1), "{what}");
        assert_eq!(
            desk.key(2),
            format!("exe:{}", program.to_lowercase()),
            "{what}"
        );
    }
}

#[test]
fn steam() {
    let steam = r"C:\Program Files (x86)\Steam";
    let mut desk = Desk::new();
    desk.add(1, EXPLORER_PID, &format!(r"{steam}\steam.exe"));
    // Steam's windows are this one's.
    let helper = format!(r"{steam}\bin\cef\cef.win7x64\steamwebhelper.exe");
    desk.add(2, 1, &helper).window();
    desk.add(3, 2, &helper);
    // A game without a window yet, and its own helper.
    let game = format!(r"{steam}\steamapps\common\Portal 2");
    desk.add(4, 1, &format!(r"{game}\portal2.exe"));
    desk.add(5, 4, &format!(r"{game}\bin\report.exe"));
    let row = desk.key(1);
    assert_eq!((desk.key(2), desk.key(3)), (row.clone(), row.clone()));
    assert_ne!(desk.key(4), row);
    assert_eq!(desk.key(5), desk.key(4));
}

#[test]
fn rule_9_programs_of_a_terminal_or_an_editor() {
    let mut desk = Desk::new();
    desk.add(1, EXPLORER_PID, TERMINAL).window();
    desk.add(2, 1, POWERSHELL);
    desk.add(3, 2, NODE);
    let node = r"c:\program files\nodejs\node.exe";
    assert_eq!(desk.row(3), own_row(&format!("exe:{node}"), "node"));
    assert!(desk.row(2).own_row, "a shell in a tab");
    assert!(!desk.row(1).own_row);
    // A child in the same folder stays with it.
    desk.add(4, 3, r"C:\Program Files\nodejs\esbuild.exe");
    assert_eq!(desk.row(4), desk.row(3));
    // The editor's own processes, and what runs in its terminal.
    let code = r"C:\Users\Ana\AppData\Local\Programs\Microsoft VS Code\Code.exe";
    desk.add(5, EXPLORER_PID, code).window();
    desk.add(6, 5, code);
    desk.add(7, 6, NODE);
    assert_eq!(desk.row(6), desk.row(5));
    assert_eq!(desk.row(5).bundle_id.as_deref(), Some("code.exe"));
    // Now two programs run in Node, so each has its own row.
    for (pid, first) in [(3, 3), (4, 3), (7, 7)] {
        let row = own_row(&format!("exe:{first}:{node}"), &format!("node ({first})"));
        assert_eq!(desk.row(pid), row, "{pid}");
    }
    // A window makes it an app, whoever started it.
    desk.add(8, 2, r"C:\Windows\System32\notepad.exe").window();
    assert_eq!(desk.key(8), r"exe:%systemroot%\system32\notepad.exe");
    // `explorer .` in a terminal: what is opened there is no program of it.
    desk.add(9, 2, r"C:\Windows\explorer.exe").window();
    desk.add(10, 9, r"C:\Apps\Tray\tray.exe");
    assert!(!desk.row(9).own_row);
    assert_eq!(desk.key(10), r"exe:c:\apps\tray\tray.exe");
}

/// Its windows are never asked, so nothing with a window may be in an own row.
#[test]
fn no_window_in_an_own_row() {
    let mut desk = Desk::new();
    desk.add(1, EXPLORER_PID, POWERSHELL).window();
    desk.add(2, 1, r"C:\Apps\Game\game.exe");
    desk.add(3, 2, r"C:\Apps\Game\game.exe").window();
    desk.add(4, 1, r"C:\Apps\Tool\tool.exe");
    desk.add(5, 4, r"C:\Apps\Tool\viewer.exe").window();
    // It started itself again: one program, and it has a window.
    assert_eq!(desk.row(2), desk.row(3));
    assert_eq!(desk.key(3), r"exe:c:\apps\game\game.exe");
    assert!(desk.row(4).own_row);
    assert_eq!(desk.key(5), r"exe:c:\apps\tool\viewer.exe");
}

#[test]
fn rule_9_names_and_sources() {
    let mut desk = Desk::new();
    desk.add(1, EXPLORER_PID, r"C:\Users\Ana\Downloads\Setup.exe")
        .window();
    let row = desk.row(1);
    assert_eq!(row.key, r"exe:c:\users\ana\downloads\setup.exe");
    assert_eq!(row.name, "A Name");
    assert_eq!(row.bundle_id.as_deref(), Some("setup.exe"));
    assert_eq!(
        row.bundle_path,
        Some(PathBuf::from(r"C:\Users\Ana\Downloads\Setup.exe"))
    );
    // A store app.
    desk.add(2, EXPLORER_PID, TERMINAL).window();
    desk.last().app_id = Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into());
    let row = desk.row(2);
    let source = r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App";
    assert_eq!(row.bundle_path, Some(PathBuf::from(source)));
    assert_eq!(row.bundle_id.as_deref(), Some("windowsterminal.exe"));
    // No path.
    desk.add(3, 4, "Strange.exe").last().facts.path = None;
    let row = desk.row(3);
    assert_eq!(row.key, "name:strange.exe");
    assert_eq!(row.bundle_path, Some(PathBuf::from("Strange.exe")));
}

/// AC-7.
#[test]
fn an_update_keeps_the_key() {
    let key = |path: &str| {
        let mut desk = Desk::new();
        desk.add(1, EXPLORER_PID, path).window();
        desk.key(1)
    };
    let discord = |v| {
        key(&format!(
            r"C:\Users\Ana\AppData\Local\Discord\app-{v}\Discord.exe"
        ))
    };
    assert_eq!(discord("1.0.9012"), discord("1.0.9200"));
    assert_eq!(
        key(TERMINAL),
        key(&TERMINAL.replace("1.21.3231.0", "1.23.10353.0"))
    );
}

/// AC-7: quit asks windows only in a row with a `bundle_path`.
#[test]
fn every_row_but_own_rows_has_a_bundle_path() {
    let mut desk = Desk::new();
    desk.add(ME, EXPLORER_PID, r"C:\B\breathbar.exe");
    desk.last().facts.path = None;
    desk.add(1, EXPLORER_PID, TERMINAL).window();
    desk.add(2, 1, NODE);
    desk.add(3, 1, "x.exe").last().facts.path = None;
    for (pid, place) in desk.places() {
        if let Place::App(row) = place {
            assert_eq!(row.bundle_path.is_none(), row.own_row, "{pid}: {row:?}");
            assert_eq!(row.key.starts_with("own:"), row.own_row, "{pid}: {row:?}");
        }
    }
}

#[test]
fn a_cycle_of_parents_ends() {
    let mut desk = Desk::new();
    desk.add(1, 2, NODE);
    desk.add(2, 1, NODE);
    for p in &mut desk.0 {
        p.facts.start = 5;
    }
    assert_eq!(desk.places().len(), 3);
}

#[test]
fn names() {
    let facts = Facts {
        pid: 1,
        ppid: None,
        start: 1,
        ours: true,
        window: false,
        name: "x".into(),
        path: Some(r"C:\Apps\My.Tool.EXE".into()),
    };
    let long = "A sentence that explains at length what this little program is good for";
    for (package, description, want) in [
        (Some("Photos"), Some("Photos.exe"), "Photos"),
        (None, Some(" Google Chrome "), "Google Chrome"),
        (Some(""), Some("Chrome"), "Chrome"),
        (None, Some(long), "My.Tool"),
        (None, None, "My.Tool"),
    ] {
        assert_eq!(row_name(package, description, &facts), want);
    }
    let file = |path: &str| {
        shown_file_name(&Facts {
            path: Some(path.into()),
            ..facts.clone()
        })
    };
    assert_eq!(file(r"C:\a\ação.exe"), "ação");
    assert_eq!(file(r"C:\a\soffice.bin"), "soffice.bin");
    assert_eq!(file(r"C:\a\.exe"), ".exe");
    assert_eq!(file(r"C:\a\é"), "é");
}
