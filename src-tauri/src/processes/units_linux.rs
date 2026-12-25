//! PURE: which app a systemd unit belongs to (SPEC-0032 §3.7). Desktops start
//! each app in a unit that has the id of its desktop entry in its name
//! (<https://systemd.io/DESKTOP_ENVIRONMENTS/>).

use super::place::file_name;

/// The ids that one part of a cgroup path may name, the whole name first. An id
/// counts only when a desktop entry has it.
pub fn ids(part: &str) -> Vec<String> {
    if let Some(rest) = part.strip_prefix("app-") {
        app_ids(rest)
    } else if let Some(rest) = part.strip_prefix("snap.") {
        snap_id(rest).into_iter().collect()
    } else if let Some(rest) = part.strip_prefix("dbus-") {
        bus_id(rest).into_iter().collect()
    } else {
        Vec::new()
    }
}

/// `[<launcher>-]<id>-<random>.scope`, `[<launcher>-]<id>[@…].service`, `<id>.slice`.
/// An id has no `-` of its own: it is written as `\x2d`.
fn app_ids(rest: &str) -> Vec<String> {
    let name = if let Some(name) = rest.strip_suffix(".scope") {
        name.rsplit_once('-').map(|(name, _)| name)
    } else if let Some(name) = rest.strip_suffix(".service") {
        name.split('@').next()
    } else {
        rest.strip_suffix(".slice")
    };
    let Some(name) = name else {
        return Vec::new();
    };
    let without_launcher = name.split_once('-').map(|(_, id)| id);
    [Some(name), without_launcher]
        .into_iter()
        .flatten()
        .filter(|id| !id.is_empty())
        .map(unescape)
        .collect()
}

/// `<snap>.<app>-<uuid>.scope`, or with a dot before the uuid as older versions
/// wrote it. The desktop entry of a snap is called `<snap>_<app>`.
fn snap_id(rest: &str) -> Option<String> {
    let name = rest
        .strip_suffix(".scope")
        .or(rest.strip_suffix(".service"))?;
    let name = without_uuid(name).unwrap_or(name);
    let (snap, app) = name.split_once('.')?;
    let plain = !snap.is_empty() && !app.is_empty() && !app.contains('.');
    plain.then(|| unescape(&format!("{snap}_{app}")))
}

fn without_uuid(name: &str) -> Option<&str> {
    const UUID: usize = 36;
    let at = name.len().checked_sub(UUID)?;
    let uuid = name.get(at..)?;
    let is_uuid = uuid.bytes().enumerate().all(|(i, b)| match i {
        8 | 13 | 18 | 23 => b == b'-',
        _ => b.is_ascii_hexdigit(),
    });
    let name = &name[..at];
    is_uuid.then(|| name.strip_suffix(['-', '.']))?
}

/// `:1.2-<name>@<n>.service`: an app that dbus-broker started. The name on the
/// bus is the id of the entry.
fn bus_id(rest: &str) -> Option<String> {
    let name = rest.strip_prefix(':')?.strip_suffix(".service")?;
    let (_, name) = name.split_once('-')?;
    let name = name.split('@').next()?;
    (!name.is_empty()).then(|| unescape(name))
}

/// `\x2d` → `-`, as systemd writes what may not be in a name.
fn unescape(text: &str) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("\\x") {
        out.extend(&rest.as_bytes()[..at]);
        let code = rest.get(at + 2..at + 4);
        match code.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                rest = &rest[at + 4..];
            }
            None => {
                out.extend(b"\\x");
                rest = &rest[at + 2..];
            }
        }
    }
    out.extend(rest.as_bytes());
    String::from_utf8_lossy(&out).into_owned()
}

/// Each part of a cgroup path with the path up to it, the last one first.
pub fn parts(cgroup: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut end = cgroup.len();
    std::iter::from_fn(move || {
        let path = &cgroup[..end];
        let at = path.rfind('/')?;
        end = at;
        Some((&path[at + 1..], path))
    })
}

/// `cgroup` is the unit `unit`, or below it.
pub fn is_in(cgroup: &str, unit: &str) -> bool {
    cgroup
        .strip_prefix(unit)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A tab of a terminal: everything in it was started by the person in that tab.
pub fn in_terminal_tab(cgroup: &str) -> bool {
    parts(cgroup).any(|(part, _)| part.starts_with("vte-spawn-") && part.ends_with(".scope"))
}

/// The unit that GNOME and COSMIC make for a program they start has its pid:
/// `app-gnome-<id>-<pid>.scope`. Flatpak writes another number there.
pub fn made_for(unit: &str) -> Option<i32> {
    let part = file_name(unit, '/');
    let name = part.strip_prefix("app-")?.strip_suffix(".scope")?;
    let (name, pid) = name.rsplit_once('-')?;
    (!name.starts_with("flatpak-")).then(|| pid.parse().ok())?
}

pub fn is_flatpak(unit: &str) -> bool {
    file_name(unit, '/').starts_with("app-flatpak-")
}

pub fn is_snap(unit: &str) -> bool {
    file_name(unit, '/').starts_with("snap.")
}

/// Where the programs of this person are, as seen from Breathbar's own unit. The
/// uid alone does not tell: many images run as the uid of the first user, and so
/// can a service of the computer.
#[derive(Default)]
pub struct Scope<'a> {
    /// `/user.slice/user-1000.slice`. `None`: no systemd, or not in a session.
    slice: Option<&'a str>,
    /// Breathbar is in a container, as its programs are.
    contained: bool,
}

impl<'a> Scope<'a> {
    pub fn of(cgroup: Option<&'a str>) -> Self {
        Self {
            slice: cgroup.and_then(user_slice),
            contained: cgroup.is_some_and(in_container),
        }
    }

    pub fn has(&self, cgroup: &str) -> bool {
        self.contained
            || (!in_container(cgroup) && self.slice.is_none_or(|slice| is_in(cgroup, slice)))
    }
}

fn user_slice(cgroup: &str) -> Option<&str> {
    let is_user = |part: &str| part.starts_with("user-") && part.ends_with(".slice");
    parts(cgroup).find_map(|(part, path)| is_user(part).then_some(path))
}

/// A container of Docker, Podman or Kubernetes. Each writes the id of the
/// container in its own way, but the id is always 64 hexadecimal digits.
fn in_container(cgroup: &str) -> bool {
    const ID: usize = 64;
    let is_id = |run: &str| run.len() == ID;
    cgroup.split(|c: char| !c.is_ascii_hexdigit()).any(is_id)
}

/// Below `session.slice`, where desktops keep their own programs.
pub fn in_session(cgroup: &str) -> bool {
    parts(cgroup).any(|(part, _)| part == "session.slice")
}

/// The session bus starts apps too, and on Ubuntu they stay in its unit. So do
/// the apps that the portal opens for a Flatpak or a Snap.
pub fn in_a_starter(cgroup: &str) -> bool {
    parts(cgroup).any(|(part, _)| {
        matches!(part, "dbus.service" | "dbus-broker.service")
            || (part.starts_with("xdg-desktop-portal") && part.ends_with(".service"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "0f7c8c4e-7a53-4d4e-9a54-5f8b1d1c2e3f";

    #[test]
    fn units() {
        let snap = format!("snap.firefox.firefox-{UUID}.scope");
        let old_snap = format!("snap.code.code.{UUID}.scope");
        let hook = format!("snap.firefox.hook.configure-{UUID}.scope");
        let cases: &[(&str, &[&str])] = &[
            // GNOME, KDE, Flatpak, autostart.
            (
                "app-gnome-org.gnome.Nautilus-4242.scope",
                &["gnome-org.gnome.Nautilus", "org.gnome.Nautilus"],
            ),
            (
                r"app-gnome-google\x2dchrome-4242.scope",
                &["gnome-google-chrome", "google-chrome"],
            ),
            (
                "app-org.kde.dolphin@a1b2c3d4e5f60718293a4b5c6d7e8f90.service",
                &["org.kde.dolphin"],
            ),
            (
                "app-org.kde.konsole-a1b2c3d4e5f60718293a4b5c6d7e8f90.scope",
                &["org.kde.konsole"],
            ),
            (
                "app-flatpak-org.mozilla.firefox-12345.scope",
                &["flatpak-org.mozilla.firefox", "org.mozilla.firefox"],
            ),
            (r"app-com.x.y\x2dz@autostart.service", &["com.x.y-z"]),
            ("app-org.x.service", &["org.x"]),
            ("app-org.gnome.Terminal.slice", &["org.gnome.Terminal"]),
            // Snap, with and without the old dot.
            (&snap, &["firefox_firefox"]),
            (&old_snap, &["code_code"]),
            ("snap.foo-bar.baz.service", &["foo-bar_baz"]),
            (&hook, &[]),
            // The session bus of Fedora.
            (
                "dbus-:1.2-org.gnome.Weather@0.service",
                &["org.gnome.Weather"],
            ),
            (r"dbus-:1.23-org.x\x2dy@12.service", &["org.x-y"]),
            // No app.
            ("vte-spawn-0f7c.scope", &[]),
            ("app.slice", &[]),
            ("app-.slice", &[]),
            ("app-4242.scope", &[]),
            ("app-x.socket", &[]),
            ("session-2.scope", &[]),
            ("dbus.service", &[]),
            ("dbus-broker.service", &[]),
            ("snap.foo.scope", &[]),
            ("snap.scope", &[]),
            ("", &[]),
        ];
        for (part, want) in cases {
            assert_eq!(ids(part), *want, "{part}");
        }
    }

    #[test]
    fn escapes() {
        assert_eq!(unescape(r"a\x2db\x2Bc"), "a-b+c");
        assert_eq!(unescape(r"caf\xc3\xa9"), "café");
        for broken in [r"a\x", r"a\x2", r"a\xzz", r"\x\x", "é\\x"] {
            assert_eq!(unescape(broken), broken);
        }
    }

    #[test]
    fn paths() {
        let app = "/user.slice/app.slice/app-org.gnome.Terminal.slice";
        let tab = format!("{app}/vte-spawn-{UUID}.scope");
        let found: Vec<_> = parts(&tab).map(|(part, path)| (part, path.len())).collect();
        assert_eq!(found.len(), 4);
        assert_eq!(found[1], ("app-org.gnome.Terminal.slice", app.len()));
        assert_eq!(found[3], ("user.slice", "/user.slice".len()));
        assert!(is_in(&tab, app) && is_in(app, app));
        assert!(!is_in(
            "/user.slice/app.slice/app-org.gnome.Terminal.sliced",
            app
        ));
        assert!(in_terminal_tab(&tab) && !in_terminal_tab(app));
        assert_eq!(parts("").count(), 0);
        let bus = "/user@1000.service/session.slice/dbus.service";
        assert!(in_session(bus) && in_a_starter(bus));
        assert!(!in_session(app) && !in_a_starter(app));
        assert!(in_session("/session.slice/org.gnome.Shell@wayland.service"));
        assert!(in_a_starter("/session.slice/xdg-desktop-portal.service"));
        assert!(in_a_starter(
            "/session.slice/xdg-desktop-portal-gnome.service"
        ));
        assert!(!in_a_starter("/session.slice/xdg-document-portal.service"));
    }

    #[test]
    fn what_a_unit_was_made_for() {
        for (part, pid) in [
            ("app-gnome-org.gnome.Nautilus-4242.scope", Some(4242)),
            ("app-cosmic-com.system76.CosmicTerm-10.scope", Some(10)),
            ("app-flatpak-org.mozilla.firefox-4242.scope", None),
            (
                "app-org.kde.konsole-a1b2c3d4e5f60718293a4b5c6d7e8f90.scope",
                None,
            ),
            ("app-org.x@4242.service", None),
            ("session-2.scope", None),
            ("", None),
        ] {
            let unit = format!("/user.slice/app.slice/{part}");
            assert_eq!(made_for(&unit), pid, "{part}");
            assert_eq!(is_flatpak(&unit), part.contains("flatpak"), "{part}");
        }
    }

    #[test]
    fn whose_part_of_the_tree() {
        let mine = "/user.slice/user-1000.slice";
        for below in ["", "/session-2.scope", "/user@1000.service/app.slice/x"] {
            assert_eq!(user_slice(&format!("{mine}{below}")), Some(mine));
        }
        for other in ["/system.slice/x.service", "/user.slice", "/init.scope", ""] {
            assert_eq!(user_slice(other), None, "{other}");
        }
        let id = "0123456789abcdef".repeat(4);
        for container in [
            format!("/system.slice/docker-{id}.scope"),
            format!("/docker/{id}"),
            format!("{mine}/user@1000.service/user.slice/libpod-{id}.scope/container"),
            format!("/kubepods.slice/cri-containerd-{id}.scope"),
        ] {
            assert!(in_container(&container), "{container}");
        }
        let container = format!("/system.slice/docker-{id}.scope");
        let desktop = format!("{mine}/session-2.scope");
        for (from, cgroup, has) in [
            (Some(desktop.as_str()), mine, true),
            (Some(&desktop), "/system.slice/x.service", false),
            (
                Some(&desktop),
                "/user.slice/user-10001.slice/x.scope",
                false,
            ),
            (Some(&desktop), &container, false),
            (Some("/"), "/system.slice/x.service", true),
            (None, "/system.slice/x.service", true),
            (None, &container, false),
            (Some(&container), &container, true),
        ] {
            assert_eq!(Scope::of(from).has(cgroup), has, "{from:?} {cgroup}");
        }
        for not in [
            "app-org.kde.dolphin@a1b2c3d4e5f60718293a4b5c6d7e8f90.service".to_owned(),
            format!("/x-{id}0.scope"),
            format!("/snap.firefox.firefox-{UUID}.scope"),
        ] {
            assert!(!in_container(&not), "{not}");
        }
    }
}
