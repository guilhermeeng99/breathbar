//! PURE: programs that run other people's programs, off macOS (SPEC-0032 §3.2):
//! Python, Java, Electron, a virtual machine. A row made from one says nothing about what
//! runs in it, so two that run at once are never one row.

use std::collections::{HashMap, HashSet};

use super::aggregate::Row;
use super::place::{Place, Walk};

/// Shells of Linux. One shows no window of its own and starts what it is told to.
#[cfg(any(test, target_os = "linux"))]
pub fn is_shell(program: &str) -> bool {
    matches!(
        program,
        "sh" | "bash" | "dash" | "zsh" | "fish" | "ksh" | "busybox"
    )
}

/// In lower case, without `.exe`. The programs behind `gjs`, `mono` and Debian's
/// `ruby` and `perl` are called `gjs-console`, `mono-sgen`, `ruby3.2`, `perl5.38`.
pub fn is_shared_runtime(program: &str) -> bool {
    const NAMES: [&str; 13] = [
        "java", "javaw", "node", "nodejs", "deno", "bun", "dotnet", "mono", "gjs", "ruby", "perl",
        "wscript", "cscript",
    ];
    const PREFIXES: [&str; 9] = [
        "python",
        "electron",
        "wine",
        "gjs-console",
        "mono-sgen",
        "autohotkey",
        "qemu-system",
        "ruby",
        "perl",
    ];
    // `ruby3.2` and `perl5.38`, not `rubymine`.
    let versioned = |prefix: &str| {
        let rest = program.strip_prefix(prefix);
        rest.is_some_and(|r| !matches!(prefix, "ruby" | "perl") || r.starts_with(char::is_numeric))
    };
    NAMES.contains(&program) || PREFIXES.into_iter().any(versioned)
}

/// The row was made from the file of a runtime: `exe:/usr/bin/java`, also with
/// the pid that `split` adds.
pub fn is_runtime_row(key: &str) -> bool {
    let key = key.strip_prefix("own:").unwrap_or(key);
    let program = key.strip_prefix("exe:").or(key.strip_prefix("name:"));
    program.is_some_and(|program| {
        let file = program.rsplit(['/', '\\', ':']).next().unwrap_or(program);
        let file = file.to_lowercase();
        is_shared_runtime(file.strip_suffix(".exe").unwrap_or(&file))
    })
}

/// Two programs that run in one runtime have the same file, so rule 9 gives them
/// one key. With more than one tree of processes behind such a key, each tree gets
/// a row of its own, with the pid of its first process in key and name. One tree
/// alone keeps the plain key, so a muted app stays muted.
///
/// `runs`: the key that a process gives by itself, if it is a runtime.
pub fn split(walk: &mut Walk, runs: impl Fn(usize) -> Option<String>) {
    let order = walk.order();
    let made_here = |&i: &usize| {
        let key = &walk.row(i)?.key;
        let plain = key.strip_prefix("own:").unwrap_or(key);
        (runs(i)? == plain).then(|| key.clone())
    };
    let shared: HashSet<String> = order.iter().filter_map(made_here).collect();
    // The first process of the tree of each one.
    let mut top: HashMap<usize, usize> = HashMap::new();
    for &i in &order {
        let Some(key) = walk.row(i).and_then(|row| shared.get(&row.key)) else {
            continue;
        };
        let same = |&a: &usize| walk.row(a).is_some_and(|row| row.key == *key);
        let above = walk.ancestors(i).find(same).map(|above| top[&above]);
        top.insert(i, above.unwrap_or(i));
    }
    // A tree without the program itself was given to it, as the services of Wine
    // are: it is no second program.
    let with_program = order.iter().filter(|&i| made_here(i).is_some());
    let real: HashSet<usize> = with_program.map(|i| top[i]).collect();
    let mut tops: HashMap<&str, usize> = HashMap::new();
    for row in real.iter().filter_map(|&i| walk.row(i)) {
        *tops.entry(&row.key).or_default() += 1;
    }
    let of_many = |(&i, &top): (&usize, &usize)| {
        let row = walk.row(i)?;
        let many = tops.get(row.key.as_str()).is_some_and(|&tops| tops > 1);
        many.then(|| (i, of_tree(row, walk.pid(top))))
    };
    let rows: Vec<(usize, Row)> = top.iter().filter_map(of_many).collect();
    for (i, row) in rows {
        walk.set(i, Place::App(row));
    }
}

/// `exe:/usr/bin/java` → `exe:4242:/usr/bin/java`. The pid comes before the path:
/// whoever reads a key looks at the end of it for the name of the program.
fn of_tree(row: &Row, pid: i32) -> Row {
    let (own, plain) = match row.key.strip_prefix("own:") {
        Some(plain) => ("own:", plain),
        None => ("", row.key.as_str()),
    };
    let (kind, program) = plain.split_once(':').unwrap_or(("", plain));
    Row {
        key: format!("{own}{kind}:{pid}:{program}"),
        name: format!("{} ({pid})", row.name),
        ..row.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::super::place::{Facts, own_row};
    use super::*;

    #[test]
    fn shared_runtimes() {
        for name in [
            "python",
            "python3",
            "python3.12",
            "pythonw",
            "java",
            "javaw",
            "node",
            "bun",
            "electron",
            "electron33",
            "dotnet",
            "mono",
            "mono-sgen",
            "ruby",
            "ruby3.2",
            "perl",
            "perl5.38",
            "gjs",
            "gjs-console",
            "wine",
            "wine64-preloader",
            "wineserver",
            "autohotkey64",
            "autohotkeyu64",
            "autohotkeyux",
            "qemu-system-x86_64",
        ] {
            assert!(is_shared_runtime(name), "{name}");
        }
        for name in [
            "rubymine64",
            "javadoc",
            "chrome",
            "monodevelop",
            "nodepad",
            "perlite",
            "bash",
            "powershell",
            "qemu-img",
            "",
        ] {
            assert!(!is_shared_runtime(name), "{name}");
        }
        assert!(is_shell("bash") && !is_shell("python3"));
    }

    #[test]
    fn rows_of_runtimes() {
        for key in [
            "exe:/usr/bin/python3.12",
            "exe:4242:/usr/bin/python3.12",
            r"exe:c:\python312\pythonw.exe",
            r"exe:77:c:\python312\pythonw.exe",
            "own:exe:/usr/bin/node",
            "name:Electron",
            "own:name:12:java",
        ] {
            assert!(is_runtime_row(key), "{key}");
        }
        for key in [
            "python3",
            "org.x.java",
            "exe:/usr/bin/mpv",
            "name:hades.exe",
            "",
        ] {
            assert!(!is_runtime_row(key), "{key}");
        }
    }

    /// `(pid, parent, key)`, in the order of their start.
    fn split_rows(procs: &[(i32, i32, &str)], runtime: &[i32]) -> Vec<(i32, String, String)> {
        let facts: Vec<Facts> = procs
            .iter()
            .enumerate()
            .map(|(i, &(pid, ppid, _))| Facts {
                pid,
                ppid: Some(ppid),
                start: i as u64,
                ours: true,
                window: false,
                name: String::new(),
                path: None,
            })
            .collect();
        let mut walk = Walk::new(facts.iter());
        for (i, (_, _, key)) in procs.iter().enumerate() {
            let own = key.strip_prefix("own:");
            let mut row = own_row(own.unwrap_or(key), "x");
            if own.is_none() {
                row.key = (*key).to_owned();
            }
            walk.set(i, Place::App(row));
        }
        split(&mut walk, |i| {
            let key = procs[i].2;
            let plain = key.strip_prefix("own:").unwrap_or(key);
            runtime.contains(&procs[i].0).then(|| plain.to_owned())
        });
        let row = |i: usize| walk.row(i).unwrap();
        (0..procs.len())
            .map(|i| (procs[i].0, row(i).key.clone(), row(i).name.clone()))
            .collect()
    }

    #[test]
    fn one_row_per_tree() {
        const JAVA: &str = "exe:/usr/bin/java";
        // 1 started 2, which started 3 through a shell; 5 is another program.
        let procs = [
            (1, 0, JAVA),
            (2, 1, "exe:/usr/bin/sh"),
            (3, 2, JAVA),
            (4, 3, JAVA),
            (5, 0, JAVA),
        ];
        let rows = split_rows(&procs, &[1, 3, 4, 5]);
        let keys: Vec<&str> = rows.iter().map(|(_, key, _)| key.as_str()).collect();
        let first = "exe:1:/usr/bin/java";
        assert_eq!(
            keys,
            [
                first,
                "exe:/usr/bin/sh",
                first,
                first,
                "exe:5:/usr/bin/java"
            ]
        );
        assert_eq!((rows[3].2.as_str(), rows[4].2.as_str()), ("x (1)", "x (5)"));
        // One tree alone keeps its key and name: a muted app stays muted.
        let rows = split_rows(&procs[..4], &[1, 3, 4]);
        assert_eq!((rows[0].1.as_str(), rows[0].2.as_str()), (JAVA, "x"));
    }

    #[test]
    fn what_is_split() {
        // Rows of a terminal too, and rows with the name of a script.
        for key in ["own:exe:/usr/bin/node", "own:name:job.py", "name:game.exe"] {
            let rows = split_rows(&[(1, 0, key), (2, 0, key)], &[1, 2]);
            assert_ne!(rows[0].1, rows[1].1, "{key}");
            let own = key.starts_with("own:");
            assert_eq!(rows[0].1.starts_with("own:"), own, "{key}");
        }
        // Not a program that runs only itself, nor an app with an entry.
        let same = |key, runtime: &[i32]| {
            let rows = split_rows(&[(1, 0, key), (2, 0, key)], runtime);
            rows[0].1 == key && rows[1].1 == key
        };
        assert!(same("exe:/usr/bin/mpv", &[]));
        let procs = [(1, 0, "org.x"), (2, 0, "org.x")];
        let rows = split_rows(&procs, &[]);
        assert_eq!(rows[0].1, rows[1].1);
    }
}
