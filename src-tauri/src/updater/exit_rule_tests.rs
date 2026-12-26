//! SPEC-0022 AC-6 (§3.4 exit rule): a file that calls `prevent_exit` must
//! also name `RESTART_EXIT_CODE`, or an installed update would never relaunch.
//! A future exit handler is a named function with its own unit test
//! (`code == Some(RESTART_EXIT_CODE)` → no `prevent_exit`).

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The names of the files that break the rule.
fn violations(files: &[(String, String)]) -> Vec<String> {
    files
        .iter()
        .filter(|(_, text)| text.contains("prevent_exit") && !text.contains("RESTART_EXIT_CODE"))
        .map(|(name, _)| name.clone())
        .collect()
}

fn tree() -> Vec<(String, String)> {
    let mut paths = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut paths,
    );
    paths
        .into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            let name = p.display().to_string();
            (name.replace(std::path::MAIN_SEPARATOR, "/"), text)
        })
        .collect()
}

#[test]
fn the_tree_follows_the_exit_rule() {
    let files = tree();
    assert!(files.len() > 10, "{} files", files.len());
    assert_eq!(violations(&files), Vec::<String>::new());
}

#[test]
fn a_doctored_copy_with_a_bare_prevent_exit_fails() {
    let mut files = tree();
    let lib = files
        .iter_mut()
        .find(|(name, _)| name.ends_with("src/lib.rs"))
        .expect("lib.rs");
    lib.1
        .push_str("\nfn on_exit(api: tauri::ExitRequestApi) { api.prevent_exit(); }\n");
    let bad = violations(&files);
    assert_eq!(bad.len(), 1);
    assert!(bad[0].ends_with("src/lib.rs"));
    // The guarded form passes.
    lib_guarded(&mut files);
    assert_eq!(violations(&files), Vec::<String>::new());
}

fn lib_guarded(files: &mut [(String, String)]) {
    let lib = files
        .iter_mut()
        .find(|(name, _)| name.ends_with("src/lib.rs"))
        .expect("lib.rs");
    lib.1
        .push_str("// if code != Some(tauri::RESTART_EXIT_CODE) { api.prevent_exit() }\n");
}
