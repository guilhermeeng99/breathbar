# SPEC-0033: Windows and Linux, tray, panel and windows

| Field | Value |
| --- | --- |
| Status | Implemented (real computers open) |
| Milestone | M7 |
| Requirements | FR-1, FR-2, FR-3, FR-4, FR-5, FR-66, FR-67, FR-68, NFR-1, NFR-5, NFR-12 |
| Related ADRs | ADR-0012, ADR-0003, ADR-0005 |
| Branch / PR | [75](https://github.com/guilhermeeng99/breathbar/pull/75), step 6 of [SPEC-0030](SPEC-0030-windows-and-linux-foundation.md) §3.8 |
| Created / Done | 2026-12-25 / 2026-12-25, except AC-11 to AC-17 |

## 1. Summary

On Windows and Linux, Breathbar gets its icon near the clock, a small menu, the same panel
and the same Settings window. The panel is an ordinary borderless window beside the
taskbar. A Linux desktop that shows no tray icons gets the panel as a normal window, with
one line that says why. Two scripts measure idle CPU and memory.

## 2. Scope

**In scope**
- Icon, tooltip, menu, clicks; the panel window; Linux without a tray; Settings window.
- First run, second start, silent start at login; shortcuts; the idle measurement.

**Out of scope**
- Protection of the Mac, CI: SPEC-0030. Opening programs: SPEC-0034. Login entry,
  packages, guides: SPEC-0035.
- Numbers inside the icon, native Wayland placement (layer shell), a global hotkey.

## 3. Design

### 3.1 Files

| New file in `src-tauri/src` | System | Holds |
| --- | --- | --- |
| `panel_state.rs` | all | `HideReason`, `PanelState<P>` and their tests, moved from `panel.rs` |
| `panel_window.rs` | Windows, Linux | the panel, with the public functions of `panel.rs` (§3.4) |
| `panel_geometry_desktop.rs`, `panel_click.rs` | pure | place and size (§3.5); clicks and focus (§3.3) |
| `tray/native.rs` | macOS | the AppKit calls of `tray/mod.rs`, moved |
| `tray/native_windows.rs`, `tray/native_linux.rs` | one each | its siblings (§3.2) |
| `tray/tooltip.rs`, `tray/pixels.rs` | pure | tooltip text; glyph colour and size |
| `tray/host.rs`, `tray/host_linux.rs` | pure; Linux | what follows from the answers about the tray; the questions (§3.6) |
| `session_linux.rs`, `start.rs` | pure + one call | `GDK_BACKEND`; login start, first run, early second start (§3.7) |
| `tray/menu.rs`, `dock_none.rs` | Windows, Linux | the menu; `show` and `release` that do nothing |

The two moves and the stubs belong to PR 2 and 3 of SPEC-0030; this pull request fills the
stubs. `PanelState` becomes generic because the placement type differs; `panel.rs` uses
`PanelState<Placement>`.

| Shared file | Change | On macOS |
| --- | --- | --- |
| `lib.rs` | start order (§3.7) | same calls, same order |
| `settings/mod.rs`, `tray_display()` | mode A where no text is possible | same value |
| `settings_window.rs` | `TITLEBAR` by `cfg`; two builder options on Windows | 28.0, no option |
| `use-panel.ts`, `settings-app.tsx` | `isCommand(event)` instead of `event.metaKey` | Cmd |
| `menu-bar-page.tsx`, `panel-shell.tsx`, `main.tsx`, `controls.css`, `panel.css` | §3.2, §3.6, §3.8 | not active |

```toml
# Windows block
tauri-plugin-single-instance = "2"
windows = { version = "0.62", features = ["Win32_Foundation", "Win32_UI_WindowsAndMessaging"] }
windows-registry = "0.101"
# Linux block
tauri = { version = "2.13", features = ["linux-ksni"] }
tauri-plugin-single-instance = "2"
gio = "0.22"
```

### 3.2 Icon, tooltip and menu

`tray::create` and `apply` keep their logic and call what each system has:
`image(&AppHandle, Glyph, bool) -> (Image<'static>, bool)`,
`set_title(&TrayIcon, Option<Title>) -> bool`,
`set_tooltip(&TrayIcon, &str) -> tauri::Result<()>`,
`set_label(&TrayIcon, String) -> bool`, `after_build(&TrayIcon)`,
`on_event(&AppHandle, TrayIconEvent)`. Off macOS, `set_title`, `set_label` and
`after_build` do nothing and report success. `TRAY_ID` is `"breathbar"` on Linux, where
desktops store choices under that name.

**Glyph.** No new images: `pixels.rs` works on the 44 px glyphs of the Mac with
`tint(&[u8], Rgb) -> Vec<u8>` (new colour, same alpha) and
`shrink(&[u8], from: u32, to: u32) -> Vec<u8>` (area average, weighted by alpha, so edges
get no dark fringe). Only the two template glyphs (level OK) are tinted. Amber and red
stay, and differ in shape too (NFR-5).
- **Windows:** white; black when `SystemUsesLightTheme` (DWORD) is not 0 in
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`. Missing or
  unreadable means dark, the Windows default. `render` reads it at each sampler tick and
  calls `set_last(None)` when it changed: no extra timer. Size: 16 px (the small icon at
  100 %) × the main monitor's scale, rounded, 16 to 44, read on the main thread when the
  icon is set and on `ScaleFactorChanged`.
- **Linux:** grey `#808080`, 44 px. No app can read the colour of the bar. This grey has
  3:1 or more on each bar we calculated; the lowest is 3.09, on Breeze Dark `#31363B`.

**Tooltip.** `tray/view.rs` does not change. `tooltip.rs` has two functions:
- `fit_tooltip(&str, max_utf16: usize) -> String`, on Windows with **127**: the field
  holds 128 UTF-16 units and `tray-icon` 0.27 does not force the final zero. A text that
  fits stays. Else the last line ("Click for details") goes if there are more than two;
  then the longest line is cut between characters and ends in "…". The longest text today
  is 161 units.
- `split_tooltip(&str) -> (String, String)`, on Linux: the first line, with the verdict,
  is the icon's title; the rest is the description. `<` and `>` become `‹` and `›`,
  because KDE can read a tooltip as rich text and app names are not ours.
- Screen readers read the tooltip on Windows and the title on Linux. Both start with the
  verdict (FR-4).

**Menu:** `menu::build(&AppHandle, Locale) -> tauri::Result<Menu<Wry>>` and
`menu::on_event(&AppHandle, &str)`. Items: `open` (`tray.menu.open`, always
`panel::show`), `settings` (`footer.settings`), a separator, `quit` (`panel.quit`, the
same `app.exit(0)` as `quit_breathbar`). The builder gets
`show_menu_on_left_click(false)`. After a change of language, `set_prefs` posts `set_menu`
to the main thread; on error the old menu stays and a line is logged.

**Display modes.** `tray_display()` uses the pure
`shown_mode(stored, text_possible: bool)`, with `cfg!(target_os = "macos")`. B, C and D
act as A; the stored value is never rewritten. The Settings page has no radio buttons
there, only `settings.display.dNote`.

### 3.3 Clicks

Only the **left** button opens or closes the panel. Right opens the menu and never
toggles; middle does nothing. Windows sends down, up and double, with the icon's
rectangle. Linux sends one "up" with a pointer position: after one click on KDE and
Cinnamon, after a double click on GNOME, whose extension keeps the single click for the
menu; an app cannot change that.

```rust
pub enum Press { Down, Up, Double }    pub enum Outcome { Show, Hide, Ignore }
impl Clicks { pub fn on_left(&mut self, press: Press, open: bool,
    last_focus_hide: Option<Instant>, now: Instant) -> Outcome; }
impl Focus { pub fn on_shown(&mut self); pub fn on_change(&mut self, focused: bool) -> bool; }
```

The trap: the press takes the focus and hides the panel, then the release opens it again.
- `Down` only stores "was open": open now, or hidden by focus loss less than 300 ms ago
  (`RESIGN_GUARD`, the Mac's number).
- `Up`: was open and still is → `Hide`; was open and is hidden → `Ignore`; was closed →
  `Show`. So a long press is safe. Without a `Down` (Linux), "was open" is computed now.
- `Up` after `Double`: `Show` if closed, else `Ignore`. A double click always ends open.

### 3.4 The panel window

`panel_window.rs` has the functions of `panel.rs` that callers use, and
`on_left(&AppHandle, Press, Option<PxRect>)`. Window calls run on the main thread. The
state is one `Mutex`, never held during a window call, read with `try_state`, because
WebView2 can deliver events during `setup`.

`app.windows` in the two configuration files differs from the base file only here:

| Field | Windows | Linux | Why |
| --- | --- | --- | --- |
| `alwaysOnTop` | `true` | `true` | on the Mac the panel class does it |
| `scrollBarStyle` | `"fluentOverlay"` | | a classic bar takes width and can start a resize loop |
| `browserAcceleratorKeys` | `false` | | no F5, Ctrl+P or Ctrl+F; copy stays |
| `height` | | `144` | GTK never makes a fixed window smaller than its first size |

- **Show:** find the place; `wake`; emit `panel:will-show`; set the frame;
  `updater::notify(PanelWillShow)`; `show`; `set_focus`; mark as shown;
  `sampler::notify(PanelShown)`; emit `panel:shown`; `privacy::refresh(PanelShown)`. With
  no monitor: a warning in the log, nothing else. The event carries `arrowX: null`, for
  which the page draws no arrow, and `noTray: true` only in §3.6.
- **Hide:** `begin_hide`; `sampler::notify(PanelHidden)`; `hide`; `rest`; emit
  `panel:hidden`. Reasons: icon click, Esc, a handoff, focus loss, a close request. The log
  says `panel: hidden` only after the window was hidden. When nobody could open the panel
  again (`tray::alone()`, §3.7), it stays.
- **Focus loss** hides only if the panel had the focus since it was shown (`Focus`).
  Otherwise the first "not focused" event would close it while it opens. On Windows the
  events come from WebView2, which also tells of a loss when the focus moves between the
  window and the page in it. So a loss counts only if `GetForegroundWindow` is another
  window than the panel.
- **Close request** (Alt+F4, close button): `api.prevent_close()`, then hide, or end the app
  if `tray::alone()`. Without `prevent_close` the window is destroyed, and Tauri ends the app
  with its last window.
- **Focus on Linux** is dropped while the window is not mapped. `show` asks again after
  100 ms (normal mapping) and 400 ms (slow window manager) if the panel is open and never
  had it. If all fail, the panel stays until a click on the icon or in the panel.
- **`rest` and `wake`:** on Windows, `hide()` and `show()` of the `tauri::Webview`, which
  set WebView2's `IsVisible` and save CPU and memory, as Microsoft documents. A resting
  page draws no frames and cannot report its height, so the first `rest` after the start
  waits for the first `set_card_height`. On Linux they do nothing.

### 3.5 Place and size

Pure, in physical pixels, y down. The sizes of `panel_geometry.rs` stay: card 360, margins
16 at the sides and below and 8 above, so the window is 392 wide.

```rust
pub struct PxRect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
pub struct Area { pub monitor: PxRect, pub work: PxRect, pub scale: f64 }
pub enum Edge { Top, Bottom, Left, Right }
pub struct Place { pub area: Area, pub edge: Edge, pub anchor: Option<PxRect> }
pub struct Frame { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
pub fn pointer_anchor(p: (f64, f64), areas: &[Area]) -> Option<PxRect>;
pub fn place(anchor: Option<PxRect>, areas: &[Area], primary: usize) -> Option<Place>;
pub fn frame(place: &Place, card_h: f64) -> Frame;
```

- **Input.** `Area` comes from Tauri's `available_monitors()`.
- **Anchor.** Windows: the rectangle of the click, else `tray.rect()`. Linux: the pointer,
  if it is on a monitor, not at (0, 0) (what Wayland reports) and within 96 logical px of
  the bar's side (about twice a normal panel). An empty rectangle, or one on no monitor,
  is no anchor.
- **Side.** A side has a bar where the work area is at least 1 px smaller. With an anchor:
  the nearest such side, or the nearest of all four when the bar hides itself. Without:
  the first of top, bottom, left, right with a bar, else bottom; so Ubuntu's top bar wins
  over its dock.
- **Position.** The window touches the work area on that side, centred on the anchor along
  the bar and kept inside the work area. Beside a vertical bar, the lower edges of card
  and icon line up. Without an anchor: the right (or lower) end of the bar, on the main
  monitor. When the bar hides itself, the panel stops at the icon.
- **Height.** `ceil((8 + card_h + 16) × scale)`. Rounding **up** matters: half a pixel
  less brings a scroll bar and a resize loop. At least 144 logical px (a card of 120), at
  most 80 % of the work area.
- **Changes.** `set_card_height` and `ScaleFactorChanged` call `frame` with the stored
  `Place`: the edge next to the bar stays, and the panel grows away from it.

On Windows one `SetWindowPos(hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER)` moves
and resizes together. It is called twice when the target's scale differs from
`window.scale_factor()`, because the move itself makes Windows resize. On Linux:
`set_size`, then `set_position`, both in logical pixels, which is how GTK counts:
`Frame::in_points(scale)` with the scale of the monitor that the frame was computed for,
size rounded up, place rounded down. With physical pixels `tao` would divide by the scale
that the window has at that moment, which can be another one. Native Wayland ignores the
position and places the window itself, normally in the centre. We accept that.

### 3.6 Linux without a tray

GNOME shows no tray icons without an extension, and there is no error.
`host_linux::start()` runs in `setup`, after `panel::init`. It asks, makes the icon and
follows the tray for the life of the app; `tray/host.rs` decides.
- `gio::bus_get_sync(Session)`; an error means no tray. Then `subscribe_to_signal` for
  `NameOwnerChanged` of `org.kde.StatusNotifierWatcher`, and `call_sync` of that program's
  property `IsStatusNotifierHostRegistered`. Not `NameHasOwner`: the bus itself answers
  that, also for a desktop that hangs. No question at the start waits longer than 1 s.
- **Host** is `Missing` (nobody has the name), `Answers` (an answer, also an error of its
  own) or `Silent` (neither within 1 s).
- **The icon** is made for `Missing` and `Answers`. For `Missing`, `ksni` waits for a tray by
  itself. For `Silent` it is not: the registration waits for the desktop on the main thread,
  without a limit, and the app would not start. The question is then asked again without
  waiting, and the icon comes with the answer.
- If the icon cannot be made, that is logged, the app goes on, and each later news of the
  tray is a new try.
- `present()` is "the icon was made **and** the host answers". Any event from the icon or
  its menu also counts as an answer.
- Do not use `gio::bus_watch_name`: its closure panics when there is no bus.

If `present()` is false when `show` runs, the panel is a **normal window**: decorated, in
the task list, not always on top, centred, 392 wide. Focus loss does not hide it; Esc and
close do. With `noTray: true` the page sets `<html data-panel="window">` (opaque, the card
fills the window) and shows `panel.noTray` as its first, muted line. If the extension
starts later, the next `show` is the normal panel.
- **Another display scale** while it is open: Linux sends no event, but GTK keeps the logical
  size. `resize` reads the monitor again, for the 80 % limit.
- **Title bar.** On X11 and XWayland the window manager draws it. On native Wayland `tao`
  gives a window that was made without a frame an empty title bar, which stays after
  `set_decorations(true)`. There `set_style` puts a `gtk::HeaderBar` with the title and a
  close button in its place, and an empty one back for the panel. Changing one for the
  other does not make GTK build the window again; removing it would.

### 3.7 Start

`session_linux::prefer_x11()` is the first statement of `run()`, the only thing `main`
calls. If `GDK_BACKEND` is unset, and `WAYLAND_DISPLAY` is not empty or `XDG_SESSION_TYPE`
is `wayland`, it sets `x11,wayland`. GTK 3 on Wayland cannot move a window, keep it on top
or hide it from the task list; through XWayland it can. A value set by the user wins. The
pure rule is `wants_x11(backend, wayland, session: Option<&OsStr>) -> bool`. `set_var` is
`unsafe` in edition 2024; its `SAFETY` comment: no other thread exists yet. Child programs
inherit the variable, so whatever starts one removes it (SPEC-0034).

Order in `run()`:
1. `prefer_x11` (Linux); context; `updater::env::prepare`.
2. Off macOS: the single-instance plugin, before all others, so a second start ends before
   it opens the log.
3. Log, notification; macOS only: nspanel, no default menu, no activation; commands;
   updater if enabled.
4. `setup` as today; on Linux `host_linux::start` in the place of `tray::create`. Last, off
   macOS: `panel::show` if `start::opens_panel(..)`.
5. macOS only: activation policy and `Reopen`, whose body becomes
   `fn reopened(&AppHandle)`: Settings forward if it is open, else the panel.

The plugin's callback ignores a start with `--login` and otherwise posts `reopened` to the
main thread. On Windows it can run in the middle of `setup`, inside a call that waits for
another program (WebView2, the taskbar). So `panel::reopen` only notes the wish until the
last step of the start (`start::SecondStarts`), which then opens the panel, also after a login
start. Opened earlier, the panel would have no sampler that knows about it.

Without a session bus on Linux there is no lock, so two copies can run, and no icon. A
hidden panel would leave a process that nobody can open or quit. `tray::alone()` is true
when there is no icon and the bus, or its absence, tells that no second start finds this
copy (nobody owns `<identifier>.SingleInstance`); "could not ask" is false. Then the close
button ends the app, with its Settings window if that is open; nothing else hides the panel
(Esc does nothing), and a login start ends at once. The plugin's own warning goes to
`tracing`, which our log does not collect.

`start.rs` has `LOGIN_ARG = "--login"`, which SPEC-0035 writes in the login entry;
`is_login_start(args) -> bool`, true when an argument after the program name is exactly
that, used by `setup` and by the plugin's callback; and the pure `opens_panel(login: bool,
first_run: bool, tray: bool, asked: bool) -> bool`: `asked || (!login && (first_run ||
!tray))`, where `asked` is the noted wish of a second start. The first run opens the panel
because Windows puts new icons behind the arrow, where nobody sees them.
`take_first_run(&Path) -> bool` creates the empty file `first-run-done` in `local_state_dir`
(SPEC-0030 §3.6) with `create_new`; any failure gives `false`, so a read-only folder does
not open the panel at every start. A login start does not call it. One log line gives
system, session type, `GDK_BACKEND`, session bus (yes or no) and tray.

### 3.8 Settings window and page

- `TITLEBAR` is 28 on macOS, 40 on Windows and 48 on Linux. It only limits the height on
  short screens. The new values are high estimates, not measured.
- On Windows the builder gets `.scroll_bar_style(ScrollBarStyle::FluentOverlay)` and
  `.browser_accelerator_keys(false)` behind `cfg`. Web views that share a data folder need
  the same style. WebView2 before 125 does not have it.
- `settings_window::tests::a_short_screen_clamps_the_height` asserts `600.0 - TITLEBAR`, and
  a macOS test asserts `TITLEBAR == 28.0`. The `tray_display()` assert in
  `settings/tests.rs` expects `shown_mode(DisplayMode::C, cfg!(target_os = "macos"))`.
- `src/lib/shortcut.ts`, `isCommand(event, os = OS)`: Cmd on macOS; elsewhere Ctrl without
  Alt or Meta (AltGr arrives as Ctrl+Alt). It serves Ctrl+, Ctrl+Q and Ctrl+W.
- Off macOS in production, `main.tsx` cancels `contextmenu`, the browser's own menu. One
  `@media (forced-colors: active)` block: borders in `CanvasText`, filled parts of meters
  and switches in `Highlight`. Windows contrast themes remove backgrounds and shadows.

### 3.9 Texts

New base keys, shown only off macOS. `pub const MENU_KEYS` (`tray.menu.open`,
`footer.settings`, `panel.quit`) is in `tray/mod.rs` with
`cfg(any(test, not(target_os = "macos")))` and joins the catalog test on every system.

| Key | en | pt-BR |
| --- | --- | --- |
| `tray.menu.open` | Open Breathbar | Abrir o Breathbar |
| `panel.noTray` | No tray icon here. On GNOME, the AppIndicator extension shows it. | Sem ícone na bandeja. No GNOME, a extensão AppIndicator mostra o ícone. |

Overrides (SPEC-0030 §3.5), the same on both systems unless two texts are given:

| Key | en | pt-BR |
| --- | --- | --- |
| `panel.loading` | Windows: Reading your PC's data… Linux: Reading your computer's data… | Windows: Lendo os dados do seu PC… Linux: Lendo os dados do seu computador… |
| `settings.display.dNote` | Windows: Windows shows only the icon near the clock. Point at it to read the details. Linux: Here Breathbar shows only its icon. The details are in the panel. | Windows: O Windows mostra só o ícone perto do relógio. Passe o mouse nele para ler os detalhes. Linux: Aqui o Breathbar mostra só o ícone. Os detalhes ficam no painel. |
| `settings.page.menuBar` | Icon | Ícone |
| `footer.settings` | Settings | Configurações |
| `settings.window.title` | Breathbar Settings | Configurações do Breathbar |
| `settings.error.load` | Couldn't read your settings. Close this window and open it again. | Não consegui ler suas configurações. Feche esta janela e abra de novo. |
| `apps.mute.errorFull` | You can mute up to 100 apps. Unmute one in Settings. | Limite de 100 apps silenciados. Libere algum em Configurações. |

### 3.10 Idle measurement

`scripts/measure-idle.ps1` and `scripts/measure-idle-linux.sh` measure the program given as
the first argument, or the installed app without one, without administrator rights. They stop if Breathbar is already open, start it with
`--login` (no panel), wait 60 s and take 121 samples, 5 s apart: 10 minutes, as on the
Mac. With the argument `opened` they first ask the person to open and close the panel
once. They count Breathbar and its child processes, and end only the copy they started.

| | CPU, in % of one core | Memory |
| --- | --- | --- |
| Windows | growth of kernel and user time | sum of `WorkingSetPrivate`, from `Win32_PerfFormattedData_PerfProc_Process` |
| Linux | growth of `utime + stime` in `/proc/<pid>/stat` | sum of `Pss` in `/proc/<pid>/smaps_rollup` |

The one for Linux also prints the average for each kind of process (`breathbar`,
`WebKitWebProcess`, `WebKitNetworkProcess`), and how much of it is anonymous, so not
from files.

They print both averages against NFR-1 (1 % and 150 MB) and the versions of system and web
view, but no name of a person, computer or file. What cannot be read is "unknown", never
0. A manual workflow, `measure-idle.yml`, runs them on the CI images (Linux with
`xvfb-run` and `dbus-run-session`): a trend, not a check. It builds the program first with
`bun tauri build --no-bundle -- --locked` and passes its path. Its one trigger is
`workflow_dispatch`; `permissions: contents: read` and no other; no `secrets.`, no
`environment`, no cache; every action has a SHA pin already used in this repository. The
test of SPEC-0035 AC-8 reads this file too.

## 4. Acceptance criteria

- [x] AC-1: macOS passes SPEC-0030 §3.2; `cargo tree` there has no new crate.
- [x] AC-2: For every height, `frame` keeps the edge next to the bar and stays in the work
      area: bar on each side, bar that hides itself, second monitor at 150 %. From 100 to
      225 % it is never lower than the page asked, except at the 80 % limit.
- [x] AC-3: Without an anchor `place` gives a corner of the main monitor, without monitors
      `None`. A pointer at (0, 0), off the monitors or far from the bar is no anchor.
- [x] AC-4: One click never hides and shows; a double click ends open; no hide before a
      first focus.
- [x] AC-5: A fitted tooltip has at most 127 UTF-16 units and the verdict first.
- [x] AC-6: Off macOS each stored display mode acts as A and stays in the file.
- [x] AC-7: Tinted glyphs have 3:1 or more on known bars; `shrink` keeps a flat colour.
- [x] AC-8: `wants_x11` and `opens_panel` are right in every case, also after a second start
      that came too early; the first run is once; `is_login_start` accepts only the exact
      argument.
- [x] AC-9: The repeated `app.windows` differ from the base only as in §3.4.
- [x] AC-10: Shortcuts use Cmd on macOS, Ctrl elsewhere, not AltGr. Off macOS the page has
      no radio button. The no-tray line needs `noTray: true`.
- [ ] AC-11: Windows 10 and 11: left click opens and closes the panel beside the taskbar;
      right click only opens the menu; Esc, a click outside and Alt+F4 hide it and the app
      keeps running.
- [ ] AC-12: Windows: the glyph is readable on a light and a dark taskbar and follows a
      change without a restart; Narrator reads the verdict.
- [ ] AC-13: KDE and Cinnamon: one click opens the panel near the bar. GNOME with the
      extension: the menu and a double click open it.
- [ ] AC-14: GNOME without the extension: a manual start shows the window and the line, a
      start with `--login` shows nothing; once the extension is on, the next open is the
      normal panel.
- [ ] AC-15: A second start opens the first copy's panel or Settings; one process remains.
- [ ] AC-16: Both scripts ran on a real computer; §7 has the numbers, or a decision.
- [x] AC-17: Linux: a tray that hangs costs the start at most 1 s for each question; an icon
      that could not be made never counts as one; the app never stays without a way to
      reach it. The window has the same width at every display scale.

## 5. Test plan

"CI" is `cargo test` on the three systems. Friends use
[`docs/test-preview.md`](../test-preview.md).

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | CI on macOS; `cargo tree` and `git diff` in the pull request | partly |
| AC-2, AC-3 | `panel_geometry_desktop::tests`: `each_edge_is_kept`, `a_hidden_bar_uses_the_icon`, `a_second_monitor_with_another_scale`, `heights_are_rounded_up`, `no_anchor_uses_the_corner`, `a_dock_does_not_win_over_the_top_bar`, `a_far_pointer_is_no_anchor` | yes, CI |
| AC-4 | `panel_click::tests`: `one_click_is_one_change`, `a_long_press_does_not_reopen`, `a_double_click_ends_open`, `up_alone_follows_the_guard`, `focus_must_come_first` | yes, CI |
| AC-5 | `tray::tooltip::tests`: `every_verdict_fits`, `a_surrogate_pair_is_not_cut`, `markup_is_removed` | yes, CI |
| AC-6, AC-7 | `settings::tests::the_mode_is_a_where_no_text_is_possible`; `tray::pixels::tests`: `a_flat_colour_stays`, `glyphs_have_contrast_on_known_bars` | yes, CI |
| AC-8, AC-9 | `session_linux::tests::x11_first`; `start::tests`: `when_the_panel_opens`, `a_second_start_waits_for_the_end_of_the_first`, `the_first_run_is_reported_once`, `login_argument_is_exact`; `config_tests` | yes, CI |
| AC-10 | Vitest: `shortcut.test.ts`, `menu-bar-page.test.tsx`, `panel-app.test.tsx` | yes, Frontend job |
| AC-11 to AC-16 | steps for a friend; the two scripts for AC-16 | no, real computer |
| AC-17 | `tray::host::tests`, 4 tests; `panel_geometry_desktop::tests::gtk_gets_the_same_width_at_every_scale` | yes, CI |
| part of AC-11, AC-14, AC-15, AC-17 | on the CI computers: `live_ci` in `host_linux.rs` (also a tray that hangs), `native_windows.rs` and `panel_screen.rs` (also the title bar of §3.6); `scripts/check-start.sh`: first run and a later quiet start, the panel stays open, a close request hides the window, second start, also an early one, and pictures; on Linux two clicks over the session bus and a start without that bus | yes, CI |

## 6. Risks and open questions

- **Not verified:** a desktop as a person uses it. CI has no graphics card, no tray on
  Linux and no native Wayland, so the title bar there has only a test on X11, and nobody
  has seen it.
- The watcher's name can exist with no visible tray (KDE parts under GNOME). The panel
  then opens without the line, on a second start only.
- GNOME's extension answers a new icon only when the shell has finished its own start. A
  Breathbar that starts with the login waits for that, before its first measurement.
- A tray that hangs exactly between its answer and the registration of the icon still holds
  the start, without a limit: `ksni` offers none. For the same reason a tray that restarts
  and then hangs holds the main thread at the next change of the icon.
- **Memory on Linux** is above NFR-1 (§7). Not changed, because nothing was measured that
  helps: WebKit's cache model needs `webkit2gtk` as a direct dependency, and this page
  loads next to nothing; making the web view only when the panel is first asked for
  makes that opening slower, and the memory comes back with it; no GPU use may change the
  look. Not tried yet: runs of the script with
  `WEBKIT_DISABLE_COMPOSITING_MODE=1` and `WEBKIT_DISABLE_DMABUF_RENDERER=1`, also on a
  computer with a graphics card: CI has none, and drawing in software may take a part.
- XWayland can blur at fractional scaling and give a wrong pointer position; the 96 px
  rule then uses the corner.
- X11 without a compositor paints the panel's margin black. Not handled.
- With some NVIDIA drivers WebKitGTK shows an empty window.
  `WEBKIT_DISABLE_DMABUF_RENDERER=1` is a known way round, for the guide (SPEC-0035).
- On Windows the panel may appear in Alt+Tab while open. On Linux, Settings may not shrink
  with the text size.
- "Text size" of Windows also makes the page of the Settings window larger, but not that
  window: with a large value its content scrolls. The panel follows it (§9). Whether a
  Linux desktop's "Large text" does the same to WebKitGTK is not known.
- `linux-ksni` is new in Tauri 2.13. If it fails, the older backend remains, with the menu
  only.

## 7. Verification

2026-12-25, on a Mac and on the Windows and Linux computers of CI (Windows Server 2025; Ubuntu
24.04 with Xvfb, a small window manager and no tray).

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | Pass | SPEC-0030 §3.2 (a) 609 → 644 tests pass on macOS, none removed; one assert became `600.0 - TITLEBAR`, and a macOS test holds `TITLEBAR` at 28. (b) `cargo tree` for `aarch64-apple-darwin` is identical to `main` (1048 lines). (c) no diff in the protected files. (e) both `comm` commands print nothing. (f) `quit::live` 3 of 3. (g) the page as built for macOS, before and after, in headless Chromium: 52 of 52 pictures and page contents are identical (every `snapshot-*` fixture, every Settings page, modes A, C and D, light and dark). Not done: the same look in the real app |
| AC-2, AC-3 | Pass | `panel_geometry_desktop::tests`, 11 tests; AC-2 for 61 heights up to 1200 and seven scales from 100 to 225 % |
| AC-4 | Pass | `panel_click::tests`, 6 tests |
| AC-5 | Pass | `tray::tooltip::tests`, 6 tests, with the longest lines of each kind in both languages, and app names of up to 300 characters |
| AC-6, AC-7 | Pass | `the_mode_is_a_where_no_text_is_possible`; `tray::pixels::tests`, 7 tests |
| AC-8 | Pass | `x11_first`, `when_the_panel_opens`, `a_second_start_waits_for_the_end_of_the_first`, `the_first_run_is_reported_once`, `a_folder_that_cannot_be_written_is_no_first_run`, `login_argument_is_exact` |
| AC-9 | Pass | `updater::config_tests::repeated_window_differs_only_where_listed` |
| AC-10 | Pass | `shortcut.test.ts`, `menu-bar-page.test.tsx`, `panel-app.test.tsx`; 1015 frontend tests pass |
| AC-11 to AC-16 | Open | boxes in `docs/test-preview.md`. `check-start.sh` passed on both CI computers: the first run opens the panel, a close request hides it, a later start opens nothing, a second start (also after 0.4 s and 1 s) opens the panel of the first copy and ends. On Linux also: no tray gives the window, a click from the desktop hides and shows the panel, without a session bus the close button ends the app |
| AC-17 | Pass | the rules: `tray::host::tests` and `gtk_gets_the_same_width_at_every_scale`, each fails when its rule is taken out. In CI on a real bus: a tray that hangs is given up after 1.001 s, one that starts or ends is noticed within 11 ms. The width at a real scale of 200 % is not seen |

**Idle numbers** of 2026-12-25 on the [CI computers](https://github.com/guilhermeeng99/breathbar/actions/runs/51801917130): release build, `--login`, panel
never opened, 121 of 121 samples in 10 minutes. No graphics card, so not AC-16 yet.

| | CPU, of one core | Memory | Processes |
| --- | --- | --- | --- |
| Limit (NFR-1) | 1 % | 150 MB | |
| Windows Server 2025, WebView2 158 | 0.202 % | 43.4 MB, private working sets | 7 |
| Ubuntu 24.04 with Xvfb, WebKitGTK 2.52 | 0.040 % | **255.6 MB**, sum of `Pss`: **above the limit** | 3 |

A run some hours before gave 0.226 % and 41.2 MB, 0.060 % and 256.1 MB. Where the memory on
Linux is:

| Process | `Pss` | of it anonymous |
| --- | --- | --- |
| `WebKitWebProcess` | 129.7 MB | 52.8 MB |
| `breathbar` | 103.2 MB | 37.8 MB |
| `WebKitNetworkProcess` | 22.7 MB | 7.3 MB |

So 97.9 MB are memory of its own. The other 157.7 MB come from files, such as libraries and
the program itself, or are shared memory; how much of each was not measured. The Mac and the
Windows number do not count pages of files, `Pss` does (§3.10). Which one NFR-1 means on Linux
is a decision of the owner; until then the limit counts as missed.

The window look of §3.6, the Icon page and the contrast theme were also looked at in
headless Chromium with the pages built for Linux and Windows: readable, nothing cut at the
sides. That is not WebKitGTK or WebView2. `check-start.sh` and `measure-idle-linux.sh` ran
against stand-in programs and made-up `/proc` files, also with a program that dies, a
second start that fails and a process without memory numbers. The new `check-start.sh`
also ran against stand-ins with seven faults, one each: no first run, every start is a first
run, a hide that fails, a click that does nothing, an early second start that is lost, a
process that stays without a bus, a panel that closes by itself. It fails for every one;
the old script passed the six that it was given (not the lost second start).

## 8. Implementation log

### 2026-12-25

Built as in §3, with the changes of §9. `panel_window.rs` keeps the state and the order of
the steps, and `panel_screen.rs` the calls to the system.

Found on the way:
- The panel can open in `setup`, before the page listens: `panel:will-show` is then lost,
  and with it the no-tray line. The page's first height proves that it listens, so both
  events are sent again then, if the panel is open.
- Windows resizes a window for a new scale **after** the event about it. So the frame is set
  again from the event loop, not in the event.
- On Windows a page pixel is the monitor's scale times "Text size". Without the second
  factor the panel would cut its content.
- `create_new` fails when the folder is missing, which is the case on the very first run.
  `take_first_run` makes the folder first.

From a review and the first runs on CI:
- On CI with Windows the panel of the first run was hidden 65 ms after it was shown, by a
  loss of focus, and the check of the close request then passed on a closed panel. The focus
  had only moved inside the window, to the page: the next run says so in its log, and the
  panel stays open. The check now fails if it does not.

For whoever tests by hand, only in debug builds: `BREATHBAR_OPEN=panel|settings` opens that
window at the start and keeps the panel open without the focus; `BREATHBAR_TRAY=yes|no`
replaces the question to the desktop (Linux).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-25 | §3.1: `panel_screen.rs`, the calls of the panel to the system | `panel_window.rs` would pass 400 lines |
| 2026-12-25 | §3.5: on Windows `Area.scale` is the monitor's scale times `UISettings.TextScaleFactor`; feature `UI_ViewManagement` of `windows` | Microsoft: WebView2's scale "is the combination of the monitor DPI scale and text scaling set by the user" |
| 2026-12-25 | §3.4: with the first height the page gets `panel:will-show` and `panel:shown` again if the panel is open | the panel can open before the page listens |
| 2026-12-25 | §3.6: `window_frame(&Area, card_h)` | the normal window has no arrow and no shadow margins |
| 2026-12-25 | §3.7: `take_first_run` makes the folder; `BREATHBAR_OPEN` and `BREATHBAR_TRAY` in debug builds | first run on a new computer; pictures on CI |
| 2026-12-25 | §5: `live_ci` tests and a larger `check-start.sh` with `check-start.ps1` | CI has the only real Windows and Linux computers of the project |
| 2026-12-25 | §3.4, §3.7: Linux without a session bus: the close button ends the app, a login start ends at once | a hidden panel left a process that nobody could reach |
| 2026-12-25 | §3.6: the host itself is asked, not the bus; `Silent` delays the icon | a desktop that hangs held the whole start |
| 2026-12-25 | §3.6: `present()` needs an icon that exists; a failed one is tried again | a restart of the tray counted as an icon |
| 2026-12-25 | §3.5, §3.6: logical pixels on Linux | half the width after a change of the display scale |
| 2026-12-25 | §3.6: title bar on native Wayland | the window had no close button |
| 2026-12-25 | §3.7: a second start during `setup` is noted, until its last step, and opens the panel there | on Windows it was lost, or opened the panel before the sampler could know |
| 2026-12-25 | §3.4: on Windows a loss of focus counts only with another window in front | the first panel closed by itself on CI |
| 2026-12-25 | §5: `check-start.sh` looks at the result, not at the request | three of its checks could not fail |
| 2026-12-25 | §3.10: averages for each kind of process on Linux | 256.1 MB, above NFR-1, and nobody knows where |
