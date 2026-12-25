//! PURE: what a refresh learns about one process off macOS, and the walk up its
//! parents (SPEC-0032 §3.2). The rules that use it are in `classify_windows.rs`
//! and `classify_linux.rs`.

use std::collections::HashMap;
use std::path::PathBuf;

use super::aggregate::Row;

/// The key of Breathbar's own row (rule 2): the app identifier, which is also
/// `DenyContext.self_key`.
pub const SELF_KEY: &str = "io.github.guilhermeeng99.breathbar";

/// The facts that both systems have. `classify_windows` adds the app id,
/// `classify_linux` the cgroup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub pid: i32,
    pub ppid: Option<i32>,
    /// The system's own start value: compared for equality, and for who is older.
    pub start: u64,
    /// This user's process, one that Breathbar may read and end.
    pub ours: bool,
    /// It has a window that can be asked to close (§3.6).
    pub window: bool,
    pub name: String,
    pub path: Option<String>,
}

/// Where a process goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Counted in the system row: its memory is never read as an app's.
    System,
    App(Row),
}

/// What the program of a process can be compared by, for rule 5.
pub struct Program<'a> {
    pub path: &'a str,
    /// The file name without its extension.
    pub stem: &'a str,
}

/// The processes of one refresh with their parents. The places are filled in
/// `order`, parents first, so nothing is recursive and a cycle of parent ids
/// cannot exist: a parent that is not older than its child is dropped (on
/// Windows its pid was reused).
pub struct Walk {
    pids: Vec<i32>,
    parent: Vec<Option<usize>>,
    order: Vec<usize>,
    places: Vec<Option<Place>>,
}

impl Walk {
    pub fn new<'a>(facts: impl Iterator<Item = &'a Facts>) -> Self {
        let facts: Vec<&Facts> = facts.collect();
        let index: HashMap<i32, usize> =
            facts.iter().enumerate().map(|(i, f)| (f.pid, i)).collect();
        let age = |i: usize| (facts[i].start, facts[i].pid);
        let parent = (0..facts.len())
            .map(|i| {
                let parent = *index.get(&facts[i].ppid?)?;
                (age(parent) < age(i)).then_some(parent)
            })
            .collect();
        let mut order: Vec<usize> = (0..facts.len()).collect();
        order.sort_by_key(|&i| age(i));
        Self {
            pids: facts.iter().map(|f| f.pid).collect(),
            parent,
            order,
            places: vec![None; facts.len()],
        }
    }

    /// The indexes, parents before their children.
    pub fn order(&self) -> Vec<usize> {
        self.order.clone()
    }

    /// Nearest first.
    pub fn ancestors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.parent[i], |&a| self.parent[a])
    }

    pub fn set(&mut self, i: usize, place: Place) {
        self.places[i] = Some(place);
    }

    /// The row of a process that already has its place.
    pub fn row(&self, i: usize) -> Option<&Row> {
        match self.places[i].as_ref()? {
            Place::App(row) => Some(row),
            Place::System => None,
        }
    }

    /// Rule 3: the place of the nearest ancestor that is no helper.
    pub fn above_helpers(&self, i: usize, helper: &[bool]) -> Option<Place> {
        let host = self.ancestors(i).find(|&a| !helper[a])?;
        self.places[host].clone()
    }

    /// A helper's window is a window of the program it works for: Steam's
    /// windows belong to `steamwebhelper`.
    pub fn lend_windows(&self, window: &mut [bool], helper: &[bool]) {
        for i in 0..window.len() {
            if window[i]
                && helper[i]
                && let Some(host) = self.ancestors(i).find(|&a| !helper[a])
            {
                window[host] = true;
            }
        }
    }

    /// Rule 5: the row of the nearest ancestor whose install folder holds the
    /// program. A program with a window of its own and another name is let go,
    /// because closing the starter must not touch it (Word, started by
    /// Outlook). So is any program with a window below an own row, whose
    /// windows are never asked.
    pub fn same_folder<'a>(
        &self,
        i: usize,
        window: bool,
        sep: char,
        program: impl Fn(usize) -> Option<Program<'a>>,
        install_folder: impl Fn(&'a str) -> Option<&'a str>,
    ) -> Option<Row> {
        let me = program(i)?;
        let game = steam_game(me.path, sep);
        self.ancestors(i).find_map(|a| {
            let row = self.row(a)?;
            let host = program(a)?;
            let folder = install_folder(host.path)?;
            let holds = is_inside(me.path, folder, sep)
                && game.is_none_or(|game| is_inside(host.path, game, sep));
            holds.then(|| (!window || (host.stem == me.stem && !row.own_row)).then(|| row.clone()))
        })?
    }

    pub fn finish(self) -> HashMap<i32, Place> {
        let places = self.pids.into_iter().zip(self.places);
        places.filter_map(|(pid, p)| Some((pid, p?))).collect()
    }
}

/// Rule 2.
pub fn self_row(icon: Option<PathBuf>) -> Row {
    Row {
        key: SELF_KEY.to_owned(),
        name: "Breathbar".to_owned(),
        bundle_id: Some(SELF_KEY.to_owned()),
        bundle_path: Some(icon.unwrap_or_else(|| PathBuf::from("breathbar"))),
        own_row: false,
    }
}

/// Rule 8: a program of a terminal or an editor. `key` is `exe:…` or `name:…`.
pub fn own_row(key: &str, name: &str) -> Row {
    Row {
        key: format!("own:{key}"),
        name: name.to_owned(),
        bundle_id: None,
        bundle_path: None,
        own_row: true,
    }
}

/// Programs that run other people's programs (§3.2). A row made from one says
/// nothing about whose windows it has, so its processes are always listed. In
/// lower case, without `.exe`. The programs behind `gjs`, `mono` and Debian's
/// `ruby` and `perl` are called `gjs-console`, `mono-sgen`, `ruby3.2`, `perl5.38`.
pub fn is_shared_runtime(program: &str) -> bool {
    const NAMES: [&str; 9] = [
        "java", "javaw", "node", "nodejs", "dotnet", "mono", "gjs", "ruby", "perl",
    ];
    const PREFIXES: [&str; 7] = [
        "python",
        "electron",
        "wine",
        "gjs-console",
        "mono-sgen",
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

/// The last part of a path.
pub fn file_name(path: &str, sep: char) -> &str {
    path.rsplit(sep).next().unwrap_or(path)
}

/// `soffice.bin` → `soffice`; a leading dot starts no extension.
pub fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

/// `path` is in `folder`, at any depth. `folder` has no separator at its end.
pub fn is_inside(path: &str, folder: &str, sep: char) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with(sep))
}

/// `…/steamapps/common/<game>` for a program below it. Steam's own folder holds
/// the games, but a game is not a part of Steam.
pub fn steam_game(path: &str, sep: char) -> Option<&str> {
    let mark = format!("{sep}steamapps{sep}common{sep}");
    // ASCII lower case keeps every byte where it is.
    let start = path.to_ascii_lowercase().find(&mark)? + mark.len();
    let end = path[start..].find(sep)?;
    Some(&path[..start + end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(pid: i32, ppid: i32, start: u64) -> Facts {
        Facts {
            pid,
            ppid: Some(ppid),
            start,
            ours: true,
            window: false,
            name: format!("p{pid}"),
            path: None,
        }
    }

    #[test]
    fn self_key_is_the_app_identifier() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let id = conf["identifier"].as_str().unwrap();
        assert_eq!(SELF_KEY, id.to_ascii_lowercase());
    }

    #[test]
    fn parents_come_first_and_must_be_older() {
        // 30 is the child of 20, of 10; 40 names a parent that is younger; 50
        // and 51 name each other; 60 names itself; 70 a pid that is gone.
        let all = [
            facts(30, 20, 3),
            facts(20, 10, 2),
            facts(10, 1, 1),
            facts(40, 30, 2),
            facts(50, 51, 5),
            facts(51, 50, 5),
            facts(60, 60, 6),
            facts(70, 99, 7),
        ];
        let walk = Walk::new(all.iter());
        let up = |i| walk.ancestors(i).map(|a| all[a].pid).collect::<Vec<_>>();
        assert_eq!(up(0), [20, 10]);
        assert_eq!(up(1), [10]);
        assert_eq!(up(3), [0; 0], "a reused pid");
        // A cycle ends: of the two, only the one with the higher pid keeps its parent.
        assert_eq!(up(4), [0; 0]);
        assert_eq!(up(5), [50]);
        assert_eq!(up(6), [0; 0]);
        assert_eq!(up(7), [0; 0]);
        let order: Vec<i32> = walk.order().iter().map(|&i| all[i].pid).collect();
        assert_eq!(order, [10, 20, 40, 30, 50, 51, 60, 70]);
    }

    #[test]
    fn path_parts() {
        assert_eq!(file_name("/usr/bin/node", '/'), "node");
        assert_eq!(file_name(r"c:\a b\node.exe", '\\'), "node.exe");
        assert_eq!(file_name("node", '/'), "node");
        assert_eq!(stem("soffice.bin"), "soffice");
        assert_eq!(stem(".hidden"), ".hidden");
        assert_eq!(stem("chrome"), "chrome");
        assert!(is_inside("/opt/a/b/c", "/opt/a", '/'));
        assert!(!is_inside("/opt/ab", "/opt/a", '/'));
        assert!(!is_inside("/opt/a", "/opt/a", '/'));
    }

    #[test]
    fn steam_games() {
        let game = "/home/u/.local/share/Steam/steamapps/common/Half-Life";
        assert_eq!(steam_game(&format!("{game}/bin/hl"), '/'), Some(game));
        assert_eq!(
            steam_game(r"d:\steam\steamapps\common\portal 2\portal2.exe", '\\'),
            Some(r"d:\steam\steamapps\common\portal 2")
        );
        assert_eq!(
            steam_game("/x/SteamApps/common/Dota/dota", '/'),
            Some("/x/SteamApps/common/Dota")
        );
        assert_eq!(steam_game(&format!("{game}.sh"), '/'), None);
        assert_eq!(steam_game("/home/u/.local/share/Steam/steam", '/'), None);
    }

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
            "",
        ] {
            assert!(!is_shared_runtime(name), "{name}");
        }
    }
}
