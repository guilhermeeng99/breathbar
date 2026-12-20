//! AC-3, terminal/IDE exception (§3.5): the dev-host cases, on the fixtures
//! of `tests.rs`.

use super::*;

#[test]
fn node_under_vscode_is_an_own_row_and_the_helper_stays() {
    let helper = format!(
        "{VSCODE}/Contents/Frameworks/Code Helper (Plugin).app/Contents/MacOS/Code Helper (Plugin)"
    );
    let (apps, _) = run(&[
        proc_(
            600,
            &format!("{VSCODE}/Contents/MacOS/Electron"),
            Responsible::Pid(600),
        ),
        proc_(601, &helper, Responsible::Pid(600)),
        proc_(602, "/opt/homebrew/bin/node", Responsible::Pid(600)),
    ]);
    let node = row_of(&apps, 602);
    assert_eq!(node.key, "own:exe:/opt/homebrew/bin/node");
    assert!(node.own_row);
    assert_eq!(node.name, "node");
    assert_eq!(row_of(&apps, 601).key, "com.microsoft.vscode");
    assert_eq!(row_of(&apps, 601).pids, vec![600, 601]);
}

#[test]
fn xcode_git_from_terminal_joins_xcode_and_clt_git_is_own() {
    let terminal = proc_(
        700,
        &format!("{TERMINAL}/Contents/MacOS/Terminal"),
        Responsible::Pid(700),
    );
    let git = proc_(
        701,
        &format!("{XCODE}/Contents/Developer/usr/bin/git"),
        Responsible::Pid(700),
    );
    let (apps, _) = run(&[terminal.clone(), git.clone()]);
    let row = row_of(&apps, 701);
    assert_eq!(row.key, "com.apple.dt.xcode");
    assert!(!row.own_row);
    assert!(
        row.processes[0].via_host,
        "SPEC-0014: git joined via the exception"
    );
    assert!(!row.processes[0].main_exe);
    assert!(!row_of(&apps, 700).pids.contains(&701));

    let xcode = proc_(
        702,
        &format!("{XCODE}/Contents/MacOS/Xcode"),
        Responsible::Pid(702),
    );
    let clt = proc_(
        703,
        "/Library/Developer/CommandLineTools/usr/bin/git",
        Responsible::Pid(700),
    );
    let (apps, _) = run(&[terminal, git, xcode, clt]);
    let xcode_rows: Vec<_> = apps
        .iter()
        .filter(|a| a.key == "com.apple.dt.xcode")
        .collect();
    assert_eq!(xcode_rows.len(), 1);
    assert_eq!(xcode_rows[0].pids, vec![701, 702]);
    let xcode_main = xcode_rows[0]
        .processes
        .iter()
        .find(|p| p.pid == 702)
        .unwrap();
    assert!(xcode_main.main_exe && !xcode_main.via_host);
    assert_eq!(xcode_main.ppid, Some(1));
    let clt = row_of(&apps, 703);
    assert_eq!(
        clt.key,
        "own:exe:/Library/Developer/CommandLineTools/usr/bin/git"
    );
    assert_eq!(clt.name, "git");
    assert!(clt.own_row);
}

#[test]
fn electron_from_terminal_is_one_electron_row() {
    let fw = format!("{ELECTRON}/Contents/Frameworks");
    let (apps, _) = run(&[
        proc_(
            700,
            &format!("{TERMINAL}/Contents/MacOS/Terminal"),
            Responsible::Pid(700),
        ),
        proc_(
            800,
            &format!("{ELECTRON}/Contents/MacOS/Electron"),
            Responsible::Pid(700),
        ),
        proc_(
            801,
            &format!(
                "{fw}/Electron Helper (Renderer).app/Contents/MacOS/Electron Helper (Renderer)"
            ),
            Responsible::Pid(700),
        ),
        proc_(
            802,
            &format!("{fw}/Electron Helper (GPU).app/Contents/MacOS/Electron Helper (GPU)"),
            Responsible::Pid(700),
        ),
    ]);
    let row = row_of(&apps, 800);
    assert_eq!(row.key, "com.github.electron");
    assert_eq!(row.name, "Electron");
    assert_eq!(row.pids, vec![800, 801, 802]);
    assert!(!row.own_row);
    // SPEC-0014 §3.2: every pid came through the exception; only the main
    // executable predicts a GUI pid.
    assert!(row.processes.iter().all(|p| p.via_host));
    let main: Vec<i32> = row
        .processes
        .iter()
        .filter(|p| p.main_exe)
        .map(|p| p.pid)
        .collect();
    assert_eq!(main, vec![800]);
    // No own row carries a bundle path.
    assert!(apps.iter().all(|a| a.key.starts_with("own:") == a.own_row));
    assert!(
        apps.iter()
            .filter(|a| a.own_row)
            .all(|a| a.bundle_path.is_none())
    );
}

#[test]
fn webcontent_under_terminal_is_an_own_row_named_by_its_executable() {
    let (apps, _) = run(&[
        proc_(
            700,
            &format!("{TERMINAL}/Contents/MacOS/Terminal"),
            Responsible::Pid(700),
        ),
        proc_(900, WEBCONTENT, Responsible::Pid(700)),
        proc_(901, WEBCONTENT, Responsible::Pid(700)),
    ]);
    let row = row_of(&apps, 900);
    assert_eq!(row.key, format!("own:exe:{WEBCONTENT}"));
    assert_eq!(row.name, "com.apple.WebKit.WebContent");
    assert_eq!(row.pids, vec![900, 901]);
    assert!(row.own_row && row.bundle_path.is_none());
}

#[test]
fn cargo_under_the_claude_code_cli_is_its_own_row() {
    let (apps, _) = run(&[
        proc_(
            1000,
            &format!("{CLAUDE_CLI}/Contents/MacOS/claude"),
            Responsible::Pid(1000),
        ),
        proc_(1001, "/opt/homebrew/bin/cargo", Responsible::Pid(1000)),
    ]);
    let row = row_of(&apps, 1001);
    assert_eq!(row.name, "cargo");
    assert!(row.own_row);
    assert_eq!(row_of(&apps, 1000).pids, vec![1000]);
}

#[test]
fn the_same_executable_own_and_standalone_are_two_rows() {
    let (apps, _) = run(&[
        proc_(
            700,
            &format!("{TERMINAL}/Contents/MacOS/Terminal"),
            Responsible::Pid(700),
        ),
        proc_(1100, "/opt/homebrew/bin/node", Responsible::Pid(700)),
        proc_(1101, "/opt/homebrew/bin/node", Responsible::Pid(1101)),
    ]);
    let own = row_of(&apps, 1100);
    let standalone = row_of(&apps, 1101);
    assert_eq!(
        (own.key.as_str(), own.own_row),
        ("own:exe:/opt/homebrew/bin/node", true)
    );
    assert_eq!(
        (standalone.key.as_str(), standalone.own_row),
        ("exe:/opt/homebrew/bin/node", false)
    );
}

#[test]
fn three_rustc_processes_are_one_own_row() {
    let rustc = "/Users/u/.rustup/toolchains/x/bin/rustc";
    let mut procs = vec![proc_(
        700,
        &format!("{TERMINAL}/Contents/MacOS/Terminal"),
        Responsible::Pid(700),
    )];
    procs.extend(
        (1203..1206)
            .rev()
            .map(|pid| proc_(pid, rustc, Responsible::Pid(700))),
    );
    let (apps, _) = run(&procs);
    let row = row_of(&apps, 1203);
    assert_eq!(row.name, "rustc");
    assert_eq!(row.pids, vec![1203, 1204, 1205]);
    assert_eq!(row.memory_bytes, 30 * MB);
}
