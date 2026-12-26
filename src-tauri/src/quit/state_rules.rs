//! PURE: the answers of `quit::os` on Windows and Linux from what the system
//! said (SPEC-0032 §3.9). Only `Alive` lets a request act on a process, so
//! whatever is unknown is `NotOwned`.

use super::os_types::{GuiOutcome, ProcState};

/// One process on Windows, read through a handle that stays open.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowsFacts {
    /// `CreateTime`, 100 ns units.
    pub start: Option<u64>,
    pub exited: bool,
    /// Windows stops when it ends.
    pub critical: Option<bool>,
    /// `processes::ours`.
    pub ours: bool,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn windows_state(facts: &WindowsFacts, start: u64) -> ProcState {
    match facts.start {
        _ if facts.exited => ProcState::Gone,
        None => ProcState::NotOwned,
        Some(now) if now != start => ProcState::Gone,
        Some(_) if facts.ours && facts.critical == Some(false) => ProcState::Alive,
        Some(_) => ProcState::NotOwned,
    }
}

/// One process on Linux, read while its pidfd is open.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinuxFacts {
    /// The pidfd says that it ended. Its files in `/proc` may be another's.
    pub exited: bool,
    /// State and start ticks from `stat`.
    pub stat: Option<(char, u64)>,
    /// The first number of `Uid:`.
    pub uid: Option<u32>,
}

/// `me`: the user of Breathbar. As root everything would be "ours", so nothing is.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn linux_state(facts: &LinuxFacts, start: u64, me: u32) -> ProcState {
    match facts.stat {
        _ if facts.exited => ProcState::Gone,
        None => ProcState::NotOwned,
        Some((_, now)) if now != start => ProcState::Gone,
        Some(('Z' | 'X' | 'x', _)) => ProcState::Gone,
        Some(_) if me != 0 && facts.uid == Some(me) => ProcState::Alive,
        Some(_) => ProcState::NotOwned,
    }
}

/// What the windows answered, as `(pid, accepted)`. A pid whose windows all
/// refused still has windows, so nothing is ended in its place.
pub fn outcome(asked: impl IntoIterator<Item = (i32, bool)>) -> GuiOutcome {
    let mut out = GuiOutcome::default();
    for (pid, accepted) in asked {
        if !out.gui.contains(&pid) {
            out.gui.push(pid);
        }
        out.acted += usize::from(accepted);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: u64 = 133_800_000_000_000_000;

    #[test]
    fn windows() {
        let alive = WindowsFacts {
            start: Some(START),
            exited: false,
            critical: Some(false),
            ours: true,
        };
        let state = |facts: WindowsFacts| windows_state(&facts, START);
        assert_eq!(state(alive), ProcState::Alive);
        let ended = WindowsFacts {
            exited: true,
            ..alive
        };
        assert_eq!(state(ended), ProcState::Gone);
        // The pid has another process now: 100 ns are enough to tell.
        let other = WindowsFacts {
            start: Some(START + 1),
            ..alive
        };
        assert_eq!(state(other), ProcState::Gone);
        for refused in [
            WindowsFacts {
                start: None,
                ..alive
            },
            WindowsFacts {
                critical: Some(true),
                ..alive
            },
            WindowsFacts {
                critical: None,
                ..alive
            },
            WindowsFacts {
                ours: false,
                ..alive
            },
        ] {
            assert_eq!(state(refused), ProcState::NotOwned, "{refused:?}");
        }
    }

    #[test]
    fn linux() {
        const ME: u32 = 1000;
        let alive = LinuxFacts {
            exited: false,
            stat: Some(('S', 8_412)),
            uid: Some(ME),
        };
        let state = |facts: LinuxFacts| linux_state(&facts, 8_412, ME);
        for letter in ['R', 'S', 'D', 'T', 't', 'I'] {
            let facts = LinuxFacts {
                stat: Some((letter, 8_412)),
                ..alive
            };
            assert_eq!(state(facts), ProcState::Alive, "{letter}");
        }
        for gone in [
            LinuxFacts {
                exited: true,
                ..alive
            },
            LinuxFacts {
                stat: Some(('Z', 8_412)),
                ..alive
            },
            LinuxFacts {
                stat: Some(('X', 8_412)),
                ..alive
            },
            LinuxFacts {
                stat: Some(('S', 8_413)),
                ..alive
            },
        ] {
            assert_eq!(state(gone), ProcState::Gone, "{gone:?}");
        }
        for refused in [
            LinuxFacts {
                stat: None,
                ..alive
            },
            LinuxFacts { uid: None, ..alive },
            LinuxFacts {
                uid: Some(0),
                ..alive
            },
            LinuxFacts {
                uid: Some(1001),
                ..alive
            },
        ] {
            assert_eq!(state(refused), ProcState::NotOwned, "{refused:?}");
        }
        // Breathbar as root.
        let root = LinuxFacts {
            uid: Some(0),
            ..alive
        };
        assert_eq!(linux_state(&root, 8_412, 0), ProcState::NotOwned);
    }

    #[test]
    fn windows_that_refuse_still_count() {
        assert_eq!(outcome([]), GuiOutcome::default());
        let some = outcome([(20, true), (20, true), (21, false)]);
        assert_eq!((some.gui, some.acted), (vec![20, 21], 2));
        let none = outcome([(20, false)]);
        assert_eq!((none.gui, none.acted), (vec![20], 0));
    }
}
