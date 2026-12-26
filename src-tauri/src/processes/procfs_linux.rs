//! PURE: parsers of the files of `/proc/<pid>` (SPEC-0032 §3.4). Text that
//! does not have the known form gives `None`.

/// What `stat` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat {
    /// Cut to 15 bytes by the system.
    pub name: String,
    pub state: char,
    pub ppid: i32,
    /// Its terminal, as a number of the system; 0 for none.
    pub tty: i32,
    /// User plus system time, in clock ticks.
    pub cpu_ticks: u64,
    /// Field 22, in clock ticks since the computer started.
    pub start: u64,
}

impl Stat {
    /// It ended, and only its parent still has to notice.
    pub fn is_dead(&self) -> bool {
        matches!(self.state, 'Z' | 'X' | 'x')
    }
}

/// The name may hold spaces and parentheses, so the fields start after the
/// **last** `)`.
pub fn stat(text: &str) -> Option<Stat> {
    let (_, rest) = text.split_once('(')?;
    let (name, rest) = rest.rsplit_once(')')?;
    // Field 3 is the first one here.
    let fields: Vec<&str> = rest.split_ascii_whitespace().collect();
    let field = |number: usize| fields.get(number - 3).copied();
    let mut state = field(3)?.chars();
    let (Some(state), None) = (state.next(), state.next()) else {
        return None;
    };
    let user: u64 = field(14)?.parse().ok()?;
    let system: u64 = field(15)?.parse().ok()?;
    Some(Stat {
        name: name.to_owned(),
        state,
        ppid: field(4)?.parse().ok()?,
        tty: field(7)?.parse().ok()?,
        cpu_ticks: user.checked_add(system)?,
        start: field(22)?.parse().ok()?,
    })
}

/// `statm`: resident minus shared pages.
pub fn private_pages(text: &str) -> Option<u64> {
    let mut fields = text.split_ascii_whitespace().skip(1);
    let resident: u64 = fields.next()?.parse().ok()?;
    let shared: u64 = fields.next()?.parse().ok()?;
    // The kernel reads its counters one after the other, so on a busy process
    // the second can be a little ahead.
    Some(resident.saturating_sub(shared))
}

/// `status`: the first number of `Uid:`, the real user.
pub fn uid(text: &str) -> Option<u32> {
    let line = text.lines().find_map(|line| line.strip_prefix("Uid:"))?;
    line.split_ascii_whitespace().next()?.parse().ok()
}

/// `cgroup`: the path in the unified tree, else in systemd's own old one.
pub fn cgroup(text: &str) -> Option<String> {
    let path = |start: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(start));
        line.filter(|path| path.starts_with('/') && path.len() > 1)
    };
    let old = || {
        let mut lines = text.lines().filter_map(|line| line.split_once(':'));
        lines.find_map(|(_, rest)| rest.strip_prefix("name=systemd:"))
    };
    let path = path("0::")
        .or_else(old)
        .filter(|path| path.starts_with('/'))?;
    Some(path.strip_suffix(" (deleted)").unwrap_or(path).to_owned())
}

/// The target of the `exe` link. After an update the running file is gone, and
/// the system adds a mark to its name.
pub fn program(link: &str) -> &str {
    link.strip_suffix(" (deleted)").unwrap_or(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real-looking line; `name` and `state` vary.
    fn line(name: &str, state: char) -> String {
        format!(
            "4242 ({name}) {state} 1810 4242 4242 34817 -1 4194304 81230 0 12 0 1500 321 7 9 20 0 31 0 98765 3436802048 61234 18446744073709551615 94 95 14 0 0 0 0 4096 81 0 0 0 17 3 0 0 0 0 0\n"
        )
    }

    #[test]
    fn stat_with_parentheses() {
        for name in [
            "bash",
            "Web Content",
            "a) S 1 (b",
            "(sd-pam)",
            "tmux: server",
            ")",
            "",
        ] {
            assert_eq!(
                stat(&line(name, 'S')),
                Some(Stat {
                    name: name.into(),
                    state: 'S',
                    ppid: 1810,
                    tty: 34817,
                    cpu_ticks: 1821,
                    start: 98765,
                }),
                "{name}"
            );
        }
        for (state, dead) in [
            ('S', false),
            ('R', false),
            ('T', false),
            ('Z', true),
            ('X', true),
        ] {
            assert_eq!(stat(&line("x", state)).unwrap().is_dead(), dead, "{state}");
        }
    }

    #[test]
    fn broken_stat() {
        let good = line("x", 'S');
        let cut = good.split(" 98765").next().unwrap();
        for text in [
            "",
            "4242",
            "4242 (x",
            "4242 (x)",
            cut,
            &good.replace(" 98765", " -1"),
            &good.replace(" 1500", " many"),
            &good.replace(" 34817", " pts/1"),
            &good.replace(") S", ") SS"),
        ] {
            assert_eq!(stat(text), None, "{text}");
        }
    }

    #[test]
    fn statm() {
        assert_eq!(
            private_pages("839063 61234 40120 28 0 98000 0\n"),
            Some(21_114)
        );
        assert_eq!(private_pages("0 0 0 0 0 0 0\n"), Some(0));
        assert_eq!(private_pages("10 5 6 0 0 0 0"), Some(0));
        for text in ["", "839063 61234", "839063 x 40120", "1 -2 3"] {
            assert_eq!(private_pages(text), None, "{text}");
        }
    }

    #[test]
    fn status() {
        let text = "Name:\tchrome\nUmask:\t0002\nState:\tS (sleeping)\nPid:\t42\nUid:\t1000\t1001\t1002\t1003\nGid:\t100\t100\t100\t100\n";
        assert_eq!(uid(text), Some(1000));
        for text in ["", "Name:\tUid:\n", "Uid:\n", "Uid:\tx\n", "Uid:\t-1\n"] {
            assert_eq!(uid(text), None, "{text}");
        }
    }

    #[test]
    fn cgroup_paths() {
        let path =
            "/user.slice/user-1000.slice/user@1000.service/app.slice/dbus-:1.2-org.x@0.service";
        assert_eq!(cgroup(&format!("0::{path}\n")).as_deref(), Some(path));
        assert_eq!(
            cgroup(&format!("0::{path} (deleted)\n")).as_deref(),
            Some(path)
        );
        let old = format!("12:memory:/user.slice\n1:name=systemd:{path}\n0::/\n");
        assert_eq!(cgroup(&old).as_deref(), Some(path));
        let both = format!("1:name=systemd:/old\n0::{path}\n");
        assert_eq!(cgroup(&both).as_deref(), Some(path));
        for text in [
            "",
            "0::",
            "0::/\n",
            "12:memory:/user.slice\n",
            "0::relative",
        ] {
            assert_eq!(cgroup(text), None, "{text}");
        }
    }

    #[test]
    fn deleted_program() {
        assert_eq!(
            program("/usr/lib/firefox/firefox (deleted)"),
            "/usr/lib/firefox/firefox"
        );
        assert_eq!(program("/usr/bin/node"), "/usr/bin/node");
    }
}
