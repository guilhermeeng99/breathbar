//! PURE: which windows of other programs can be asked to close (SPEC-0032
//! §3.6). `top_windows.rs` and `x11.rs` collect the facts.

/// What Windows says about one top-level window.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowFacts<'a> {
    pub visible: bool,
    /// Another window owns it: a dialog, a palette.
    pub owned: bool,
    /// `WS_EX_TOOLWINDOW`: not in the taskbar …
    pub tool: bool,
    /// … unless `WS_EX_APPWINDOW` puts it there.
    pub app: bool,
    pub class: &'a str,
}

/// Whose window it is.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// The process that made it.
    Maker,
    /// The store app inside the frame that Windows draws.
    AppInside,
    /// It does not count.
    Nobody,
}

/// A console counts for nobody: closing it ends its programs without a question.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn holder(w: &WindowFacts) -> Holder {
    if !w.visible || w.owned || (w.tool && !w.app) {
        return Holder::Nobody;
    }
    match w.class {
        "ConsoleWindowClass" => Holder::Nobody,
        "ApplicationFrameWindow" => Holder::AppInside,
        _ => Holder::Maker,
    }
}

/// The properties of one X11 window. `pid` and `protocols` as the server sends
/// them, texts as bytes.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub struct X11Facts<'a> {
    /// `_NET_WM_PID`.
    pub pid: &'a [u64],
    /// `WM_CLIENT_MACHINE`: a pid of another computer says nothing here.
    pub machine: &'a [u8],
    /// `WM_PROTOCOLS`.
    pub protocols: &'a [u64],
}

/// The program that can be asked to close this window. Without `delete`
/// (`WM_DELETE_WINDOW`) the window manager may cut the program off instead.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn x11_pid(w: &X11Facts, this_machine: &[u8], delete: u64) -> Option<i32> {
    let here = first_line(this_machine);
    if here.is_empty() || first_line(w.machine) != here || !w.protocols.contains(&delete) {
        return None;
    }
    let pid = i32::try_from(*w.pid.first()?).ok()?;
    (pid > 1).then_some(pid)
}

/// Up to the zero that some programs send, or the line end that the kernel adds.
fn first_line(text: &[u8]) -> &[u8] {
    let end = text.iter().position(|&b| b == 0 || b == b'\n');
    &text[..end.unwrap_or(text.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: WindowFacts = WindowFacts {
        visible: true,
        owned: false,
        tool: false,
        app: false,
        class: "Notepad",
    };

    #[test]
    fn windows_that_count() {
        assert_eq!(holder(&APP), Holder::Maker);
        let hidden = WindowFacts {
            visible: false,
            ..APP
        };
        let dialog = WindowFacts { owned: true, ..APP };
        let palette = WindowFacts { tool: true, ..APP };
        for w in [hidden, dialog, palette] {
            assert_eq!(holder(&w), Holder::Nobody, "{w:?}");
        }
        let in_taskbar = WindowFacts {
            app: true,
            ..palette
        };
        assert_eq!(holder(&in_taskbar), Holder::Maker);
    }

    #[test]
    fn consoles_and_store_apps() {
        let console = WindowFacts {
            class: "ConsoleWindowClass",
            ..APP
        };
        assert_eq!(holder(&console), Holder::Nobody);
        let frame = WindowFacts {
            class: "ApplicationFrameWindow",
            ..APP
        };
        assert_eq!(holder(&frame), Holder::AppInside);
        let hidden = WindowFacts {
            visible: false,
            ..frame
        };
        assert_eq!(holder(&hidden), Holder::Nobody);
    }

    const DELETE: u64 = 301;

    fn x11(pid: &[u64], machine: &[u8], protocols: &[u64]) -> Option<i32> {
        let facts = X11Facts {
            pid,
            machine,
            protocols,
        };
        x11_pid(&facts, b"tux\n", DELETE)
    }

    #[test]
    fn x11_windows_that_count() {
        assert_eq!(x11(&[4321], b"tux", &[300, DELETE]), Some(4321));
        assert_eq!(x11(&[4321], b"tux\0", &[DELETE]), Some(4321));
        // Another computer, no request to close, no pid or an absurd one.
        for (pid, machine, protocols) in [
            (&[4321][..], &b"other"[..], &[DELETE][..]),
            (&[4321], b"tux.example", &[DELETE]),
            (&[4321], b"", &[DELETE]),
            (&[4321], b"tux", &[300]),
            (&[4321], b"tux", &[]),
            (&[], b"tux", &[DELETE]),
            (&[0], b"tux", &[DELETE]),
            (&[1], b"tux", &[DELETE]),
            (&[u64::from(u32::MAX)], b"tux", &[DELETE]),
        ] {
            let got = x11(pid, machine, protocols);
            assert_eq!(got, None, "{pid:?} {machine:?} {protocols:?}");
        }
    }

    #[test]
    fn an_unknown_name_of_this_machine_matches_nothing() {
        let facts = X11Facts {
            pid: &[4321],
            machine: b"",
            protocols: &[DELETE],
        };
        assert_eq!(x11_pid(&facts, b"\n", DELETE), None);
        assert_eq!(x11_pid(&facts, b"", DELETE), None);
    }
}
