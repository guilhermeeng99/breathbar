//! PURE: rules 7 and 8 of Linux (SPEC-0032 §3.5): what a program is to the app
//! that started it, and what the unit of a process proves.

use std::collections::HashMap;

use super::apps_linux::Unit;
use super::classify_linux::{Case, entry_row};
use super::desktop_linux::DesktopEntry;
use super::install_linux::is_game_tool;
use super::place::{Place, SELF_KEY, is_inside};
use super::units_linux::made_for;

/// Why a program can be an app by itself. The first one in this order gives its
/// name to what was started together with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Apart {
    Window,
    Entry,
    /// A game, a Java program, or one that is installed in a folder of its own.
    Program,
    Wine,
    /// They only look after a program.
    Glue,
}

/// What `apart` found for a process, an app and an entry. A program with many
/// processes asks about each of them for each other one.
pub type Judged = HashMap<(usize, usize, *const DesktopEntry), Option<Apart>>;

impl Case<'_> {
    /// Rules 7 and 8: who started it, then its unit, then only itself.
    pub fn by_start(&self) -> Place {
        let app = self.app_above();
        let host = |id: &str| self.apps.is_dev_host(id);
        let mut in_terminal = app.is_some_and(|(app, _)| self.in_terminal_of(app));
        if !in_terminal {
            in_terminal = app.is_some_and(|(_, entry)| host(&entry.id));
            if let Some((app, entry)) = app.filter(|_| !in_terminal) {
                return self.started_by(app, entry);
            }
            if let Some(place) = self.by_unit() {
                return place;
            }
        }
        let unit = self.known[self.i].unit;
        in_terminal |= unit.is_some_and(|(entry, _)| host(&entry.id));
        if in_terminal && !self.window[self.i] {
            Place::App(self.own())
        } else {
            self.alone(self.i)
        }
    }

    /// The nearest ancestor that belongs to an app. Not when the process was moved
    /// to the unit of another one since; and Breathbar's own row starts no app.
    fn app_above(&self) -> Option<(usize, &DesktopEntry)> {
        let id = |a: usize| self.walk.row(a)?.bundle_id.as_deref();
        let mut above = self.walk.ancestors(self.i);
        let (app, id) = above.find_map(|a| Some((a, id(a)?)))?;
        let same_unit = self.known[self.i].in_unit_of(&self.known[app]);
        let entry = self
            .apps
            .entry(id)
            .filter(|_| id != SELF_KEY && same_unit)?;
        Some((app, entry))
    }

    /// The app opened a terminal, and `i` runs in it: a terminal that no list has,
    /// or the panel of Dolphin or Kate. A person started what is in there.
    fn in_terminal_of(&self, app: usize) -> bool {
        let tty = |i: usize| self.known[i].proc.tty;
        let below = self.walk.ancestors(self.i).take_while(|&a| a != app);
        let mut below = std::iter::once(self.i).chain(below);
        below.any(|i| tty(i) != 0 && tty(i) != tty(app))
    }

    /// Rule 7. What an app starts is a part of it, as long as nothing that was
    /// started together with it can be an app by itself. A game and all that looks
    /// after it (`lutris-wrapper`, Proton) are one program, not Lutris or Steam:
    /// ending what looks after a game ends the game.
    fn started_by(&self, app: usize, entry: &DesktopEntry) -> Place {
        let i = self.i;
        let apart = |i: usize| self.apart(i, app, entry);
        // What the app's own script, file or sandbox starts is the app itself.
        let above = &self.known[app];
        let in_file = above.is_appimage() && self.known[i].is_mounted();
        let of_sandbox = self.helper[app] && apart(i).is_none();
        if above.is_shell() || in_file || of_sandbox || self.leads_to_app(i, app, entry) {
            return Place::App(entry_row(entry));
        }
        let below = self.walk.ancestors(i).take_while(|&a| a != app);
        let first = below.filter(|&a| !self.helper[a]).last().unwrap_or(i);
        let why = apart(i);
        let looks_after = matches!(why, None | Some(Apart::Glue));
        if looks_after && self.has_two_windows(first, app, entry) {
            return Place::System;
        }
        let Some(main) = self.main_of(first, app, entry) else {
            return Place::App(entry_row(entry));
        };
        let part = match why {
            None | Some(Apart::Glue) => true,
            // The launcher of a maker and its game are two, also in one Wine.
            Some(Apart::Window) => self.known[i].title() == self.known[main].title(),
            Some(_) if self.known[i].is_wine() => self.known[main].is_wine(),
            Some(_) => self.same_program(i, main),
        };
        self.apart_place(if part { main } else { i }, entry)
    }

    /// Two programs with windows run below `first`. What looks after both ends both,
    /// and by itself after the last one. So it is in the row of neither.
    fn has_two_windows(&self, first: usize, app: usize, entry: &DesktopEntry) -> bool {
        let together = self.together(first, entry).into_iter();
        let windows = together.filter(|&i| self.apart(i, app, entry) == Some(Apart::Window));
        self.are_two(windows)
    }

    fn are_two(&self, programs: impl Iterator<Item = usize>) -> bool {
        let mut titles = programs.map(|i| self.known[i].title());
        let first = titles.next();
        titles.any(|title| Some(title) != first)
    }

    /// Of `first` and all below it, what can best be an app by itself.
    fn main_of(&self, first: usize, app: usize, entry: &DesktopEntry) -> Option<usize> {
        let together = self.together(first, entry).into_iter();
        let apart = together.filter_map(|i| Some((self.apart(i, app, entry)?, i)));
        let main = apart.min_by_key(|(why, _)| *why);
        main.map(|(_, main)| main)
    }

    /// `i` is the app itself, or starts it: a sandbox or a small program that
    /// brings updates can be above it. So it does not go with a game that the app
    /// starts later.
    fn leads_to_app(&self, i: usize, app: usize, entry: &DesktopEntry) -> bool {
        let part = |i: &usize| self.apart(*i, app, entry).is_none();
        let mut together = self.together(i, entry).into_iter();
        together.any(|a| {
            let mut up = std::iter::once(a).chain(self.walk.ancestors(a));
            self.is_app(a, entry) && up.by_ref().take_while(part).any(|up| up == i)
        })
    }

    /// It has the very name of the app, not only a like one (`lutris-wrapper`). Or
    /// it is of the app and runs itself again, as programs with web pages do.
    fn is_app(&self, i: usize, entry: &DesktopEntry) -> bool {
        let p = &self.known[i];
        if self.helper[i] || p.is_wine() {
            return false;
        }
        let of_app = p.is_named_like(entry) || p.path.is_some_and(|path| path.starts_with("/app/"));
        let again = |&j: &usize| self.known[j].is_copy_of(p);
        p.is_called(entry)
            || (of_app && !p.runs_others() && self.below.children(i).iter().any(again))
    }

    /// `first` and all below it, but not what another app started.
    fn together(&self, first: usize, entry: &DesktopEntry) -> Vec<usize> {
        let is_other = |a: usize| {
            let found = self.known[a].entry;
            found.is_some_and(|found| found.entry.id != entry.id)
        };
        self.below.all(first, is_other)
    }

    /// `None`: nothing says that it could be more than a part of the app.
    fn apart(&self, i: usize, app: usize, entry: &DesktopEntry) -> Option<Apart> {
        let key = (i, app, std::ptr::from_ref(entry));
        let known = self.judged.borrow().get(&key).copied();
        known.unwrap_or_else(|| {
            let apart = self.judge(i, app, entry);
            self.judged.borrow_mut().insert(key, apart);
            apart
        })
    }

    fn judge(&self, i: usize, app: usize, entry: &DesktopEntry) -> Option<Apart> {
        let p = &self.known[i];
        if self.helper[i] || p.is_container_tool() {
            return None;
        }
        if p.is_wine() {
            return Some(match (p.is_wine_service(), self.window[i]) {
                (true, _) => Apart::Glue,
                (false, true) => Apart::Window,
                (false, false) => Apart::Wine,
            });
        }
        if p.is_reaper() {
            return Some(Apart::Glue);
        }
        let own = p.entry.filter(|found| found.entry.id == entry.id);
        let is_app = p.is_named_like(entry) || own.is_some_and(|found| found.exact);
        if self.window[i] && !p.in_sandbox && !is_app {
            return Some(Apart::Window);
        }
        if p.entry.is_some() && own.is_none() {
            return Some(Apart::Entry);
        }
        let java = p.is_java() && !self.known[app].is_java();
        let elsewhere =
            !p.in_sandbox && !is_app && own.is_none() && self.is_elsewhere(i, app, entry);
        (p.game().is_some() || java || elsewhere).then_some(Apart::Program)
    }

    /// It is installed in a folder of its own, and that is not the app's.
    fn is_elsewhere(&self, i: usize, app: usize, entry: &DesktopEntry) -> bool {
        let folder = |i: usize| self.folders.install_folder(self.known[i].path?);
        let p = &self.known[i];
        let Some((path, own)) = p.path.zip(folder(i)) else {
            return false;
        };
        // By custom `libexec` is for programs that only other programs start.
        let service = own.contains("/libexec") || is_game_tool(own);
        let near = folder(app).is_some_and(|folder| is_inside(path, folder, '/'));
        !service && !near && !p.is_made_like(entry)
    }

    /// Both lie in one install folder or one game.
    fn same_program(&self, a: usize, b: usize) -> bool {
        let folder = |i: usize| {
            let p = &self.known[i];
            p.game().or(self.folders.install_folder(p.path?))
        };
        a == b || (folder(a).is_some() && folder(a) == folder(b))
    }

    /// The place of `i`, which is no part of the app `entry`.
    fn apart_place(&self, i: usize, entry: &DesktopEntry) -> Place {
        let other = self.known[i].entry.map(|found| found.entry);
        match other.filter(|other| other.id != entry.id) {
            Some(other) => Place::App(entry_row(other)),
            None => self.alone(i),
        }
    }

    /// Rule 9. Wine gives each program and service away when it starts it, so no
    /// parent tells whose they are. The services belong to the one Windows program
    /// beside them; of two, ending them would end both.
    fn alone(&self, i: usize) -> Place {
        let me = &self.known[i];
        if !me.is_wine_service() {
            return Place::App(self.own_program(i));
        }
        let beside = |j: &usize| {
            let p = &self.known[*j];
            p.ours && p.is_wine() && !p.is_wine_service() && p.proc.cgroup == me.proc.cgroup
        };
        let programs: Vec<usize> = self.walk.order().into_iter().filter(beside).collect();
        // One program may have started itself again.
        let is_first = |j: &usize| !self.walk.ancestors(*j).any(|a| programs.contains(&a));
        let mut first = programs.iter().copied().filter(is_first);
        match (first.next(), first.next()) {
            (Some(_), Some(_)) => Place::System,
            (one, _) => Place::App(self.own_program(one.unwrap_or(i))),
        }
    }

    /// Rule 8. A unit tells where a process was started, not what it is: what an
    /// app opens stays in its unit, also after the app has ended. So the unit names
    /// the app only for a process with a second sign.
    fn by_unit(&self) -> Option<Place> {
        let p = &self.known[self.i];
        let (entry, unit) = p.unit?;
        let host = self.apps.is_dev_host(&entry.id);
        let in_app = p.path.is_some_and(|path| path.starts_with("/app/"));
        // The tools of a Flatpak or Snap also run what a person starts in an editor.
        let sandbox = p.in_sandbox && (!host || in_app || p.in_snap_of(entry));
        let made_for_it = match unit {
            Unit::Cgroup(unit) => made_for(unit) == Some(p.proc.facts.pid),
            Unit::Snap(_) => false,
        };
        let sign = sandbox
            || made_for_it
            || p.is_named_like(entry)
            || (!host && self.is_nameless_first(entry, unit));
        if !sign || p.in_tab() {
            return None;
        }
        // What an app left behind when it ended may look after a game.
        let i = self.i;
        let left = !made_for_it && !host && !self.window[i] && !self.leads_to_app(i, i, entry);
        if left && self.has_two_windows(i, i, entry) {
            return Some(Place::System);
        }
        let main = left.then(|| self.main_of(i, i, entry)).flatten();
        let own = || Place::App(entry_row(entry));
        Some(main.map_or_else(own, |main| self.apart_place(main, entry)))
    }

    /// The oldest process of the unit is what the unit was made for. That counts
    /// when neither the entry nor the process has a name to compare: `python3
    /// main.py`.
    fn is_nameless_first(&self, entry: &DesktopEntry, unit: Unit) -> bool {
        let p = &self.known[self.i];
        let nameless = p.runs().is_none() && (p.is_runtime() || p.is_shell());
        if !nameless || !(entry.script || entry.program.is_none()) {
            return false;
        }
        let mut order = self.walk.order().into_iter();
        order.find(|&j| self.known[j].is_in(unit)) == Some(self.i)
    }
}
