//! PURE: rules 7 and 8 of Linux (SPEC-0032 §3.5): what a program is to the app
//! that started it, and what the unit of a process proves.

use super::aggregate::Row;
use super::apps_linux::Unit;
use super::classify_linux::{Case, entry_row};
use super::desktop_linux::DesktopEntry;
use super::install_linux::is_game_tool;
use super::place::{SELF_KEY, is_inside};
use super::units_linux::made_for;

/// Why a program can be an app by itself. The first one in this order gives its
/// name to what was started together with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Apart {
    Window,
    Entry,
    /// A game, a Java program, or one that is installed in a folder of its own.
    Program,
    Wine,
    /// They only look after a program.
    Glue,
}

impl Case<'_> {
    /// Rules 7 and 8: who started it, then its unit, then only itself.
    pub fn by_start(&self) -> Row {
        let app = self.app_above();
        let host = |id: &str| self.apps.is_dev_host(id);
        let in_terminal = app.is_some_and(|(_, entry)| host(&entry.id));
        if let Some((app, entry)) = app.filter(|_| !in_terminal) {
            return self.started_by(app, entry);
        }
        if let Some(row) = self.by_unit() {
            return row;
        }
        let unit = self.known[self.i].unit;
        let in_terminal = in_terminal || unit.is_some_and(|(entry, _)| host(&entry.id));
        if in_terminal && !self.window[self.i] {
            self.own()
        } else {
            self.own_program(self.i)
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

    /// Rule 7. What an app starts is a part of it, as long as nothing that was
    /// started together with it can be an app by itself. A game and all that looks
    /// after it (`lutris-wrapper`, Proton) are one program, not Lutris or Steam:
    /// ending what looks after a game ends the game.
    fn started_by(&self, app: usize, entry: &DesktopEntry) -> Row {
        let i = self.i;
        let apart = |i: usize| self.apart(i, app, entry);
        // What the app's own script, file or sandbox starts is the app itself.
        let above = &self.known[app];
        let in_file = above.is_appimage() && self.known[i].is_mounted();
        if above.is_shell() || in_file || (self.helper[app] && apart(i).is_none()) {
            return entry_row(entry);
        }
        let below = self.walk.ancestors(i).take_while(|&a| a != app);
        let first = below.last().unwrap_or(i);
        let together = self.together(first, entry);
        let main = together
            .into_iter()
            .filter_map(|i| Some((apart(i)?, i)))
            .min_by_key(|(why, _)| *why);
        let Some((_, main)) = main else {
            return entry_row(entry);
        };
        let part = match apart(i) {
            None | Some(Apart::Glue) => true,
            Some(_) if self.known[i].is_wine() => self.known[main].is_wine(),
            Some(_) => !self.window[i] && self.same_program(i, main),
        };
        self.apart_row(if part { main } else { i }, entry)
    }

    /// `first` and all below it, but not what another app started.
    fn together(&self, first: usize, entry: &DesktopEntry) -> Vec<usize> {
        let is_other = |a: usize| {
            let found = self.known[a].entry;
            found.is_some_and(|found| found.entry.id != entry.id)
        };
        let is_below = |i: usize| {
            let mut above = self.walk.ancestors(i).take_while(|&a| !is_other(a));
            i == first || above.any(|a| a == first)
        };
        let order = self.walk.order();
        order.into_iter().filter(|&i| is_below(i)).collect()
    }

    /// `None`: nothing says that it could be more than a part of the app.
    fn apart(&self, i: usize, app: usize, entry: &DesktopEntry) -> Option<Apart> {
        let p = &self.known[i];
        if self.helper[i] {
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

    /// The row of `i`, which is no part of the app `entry`.
    fn apart_row(&self, i: usize, entry: &DesktopEntry) -> Row {
        let other = self.known[i].entry.map(|found| found.entry);
        match other.filter(|other| other.id != entry.id) {
            Some(other) => entry_row(other),
            None => self.own_program(i),
        }
    }

    /// Rule 8. A unit tells where a process was started, not what it is: what an
    /// app opens stays in its unit, also after the app has ended. So the unit names
    /// the app only for a process with a second sign.
    fn by_unit(&self) -> Option<Row> {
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
        (sign && !p.in_tab()).then(|| entry_row(entry))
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
