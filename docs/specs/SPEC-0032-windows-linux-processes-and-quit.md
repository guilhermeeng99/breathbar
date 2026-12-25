# SPEC-0032: Windows and Linux, processes, app icons and quit

| Field | Value |
| --- | --- |
| Status | Implemented (real computers open). Approved in autonomous mode on 2026-12-25 |
| Milestone | M7 |
| Requirements | FR-14, FR-15, FR-30, FR-31, FR-32, FR-67, FR-68, NFR-1, NFR-3, NFR-11, NFR-12 |
| Related ADRs | ADR-0012, ADR-0005 |
| Depends on | SPEC-0030 (frame), SPEC-0005, SPEC-0011, SPEC-0014 with PR 67 merged |
| Branch / PR | step 5 of [SPEC-0030](SPEC-0030-windows-and-linux-foundation.md) §3.8 |
| Created / Done | 2026-12-25 / |

## 1. Summary

The Memory and Processor cards show the apps of a Windows or Linux computer, one row per
app, with name, icon and processes, and a row can be closed. The confirmation says what
will really happen, because the systems differ. Windows can ask a window to close or end a
program at once, with nothing in between. Linux can ask an X11 window to close, or send
`SIGTERM`, which most programs answer without asking about unsaved work.

## 2. Scope

**In scope:** our own process readers, grouping, names, icons, deny lists, quit, force
quit and their texts, for both systems.

**Out of scope**
- The causes dictionary, the app in front and "memory used"
  ([SPEC-0031](SPEC-0031-windows-linux-metrics.md)); "Open Task Manager"
  ([SPEC-0034](SPEC-0034-windows-linux-storage.md)).
- Quit through D-Bus on Linux; rows for programs of other users; asking for administrator
  or root rights; programs inside WSL, which Windows shows only as one virtual machine.

## 3. Design

### 3.1 Files

New, in `src-tauri/src`. "Pure" = compiled with `cfg(any(test, target_os = …))`: tests run
on every system.

| File | Content |
| --- | --- |
| `processes/place.rs` (pure) | `Facts`, `Place`, the walk up the parents (§3.2) |
| `processes/sampler_windows.rs`, `sampler_linux.rs` | `ProcessSampler` with the `new` and `refresh` of macOS |
| `processes/nt_windows.rs`, `procfs_linux.rs` (pure) | parsers of what the system returns (§3.3, §3.4) |
| `processes/ffi_windows.rs` | the Windows calls: list, owner, path, app id, names, fallback |
| `processes/classify_*.rs`, `hosts_*.rs` (pure) | the rules of §3.5; terminals and editors |
| `processes/known_linux.rs`, `started_linux.rs` (pure) | the rules of §3.5 for Linux: what a process says about itself; rules 7 and 8 |
| `processes/runtime.rs` (pure) | programs that run other people's programs, and their rows (§3.2) |
| `processes/desktop_linux.rs` (pure parser) | desktop entries and their index (§3.7) |
| `top_windows.rs` (Windows), `x11.rs` (Linux) | windows that can be asked to close (§3.6) |
| `icons/render_*.rs` | `data_url(&Path) -> Option<String>` (§3.8) |
| `close_rules.rs`, `quit/state_rules.rs`, `icons/{rgba,desktop_icon}.rs` (pure) | the rules behind the calls of `top_windows.rs`, `x11.rs`, `quit/os_*.rs` and `icons/render_*.rs` |
| `quit/os_*.rs`; `quit/deny_*.rs` (pure) | `SysProcs` and `AppOs` (§3.9); `check`, same signature as today (§3.10) |
| `quit/whole_row.rs` | what a request covers, and what is not in the row any more (§3.9) |

The whole diff in files that macOS compiles (first two rows: step 2 of SPEC-0030):

| File | Diff |
| --- | --- |
| `processes/group.rs` | its loop is `aggregate()` in the new `processes/aggregate.rs`, with `RawProc` and the other shared types; `cfg(any(test, target_os = "macos"))` on the macOS rules |
| `quit/os.rs` | its neutral part (types, traits, `run_gated`, `escalate`) moves to `quit/os_types.rs`, with `pub use` |
| `processes/mod.rs` | `cfg` on the macOS sampler, imports and `ProcessError`. Off macOS: our own 200 ms constant for the refresh guard, and `present_system` uses `RawProc.name` when there is no path (lower case on Windows) |
| `processes/hosts.rs`, `quit/deny.rs` | `cfg` on the macOS tables, function and tests; `pub use` of the sibling's `is_dev_host` and `check`. `DenyContext` and `DenyReason` stay shared |
| `quit/plan.rs`, `quit/mod.rs`, `icons/mod.rs` | `cfg` on `canon` and `gui_match`; choice of `os` and `AppOs::new(app)`; choice of `render` and `dispatch` |
| `panel_dto/apps.rs`, `src/lib/ipc.ts`, `quit-controls.tsx` | `quit_note` (§3.9) |
| `commands.rs`, `quit/mod.rs`, `quit/tracker.rs`, `src/lib/ipc.ts`, `src/stores/quit-store.ts` | the optional `seq` of `quit_app` (§3.9). On macOS it is not sent, and the last record is used, as today |
| `quit/mod.rs`, `quit/machine.rs`, `quit/tracker.rs`, `panel_feed.rs`, `panel_dto/apps.rs`, `src/lib/{ipc,quit-flow}.ts`, `quit-controls.tsx` | requests for the whole row (§3.9). On macOS `RowInfo.whole` is `None`, `Entry.whole_row` too, `quit_row` empty and `quitRunning` not in the JSON, so the code of today runs |

### 3.2 Shared shape

```rust
// aggregate.rs: the loop, totals, CPU maths and order of today's group()
fn aggregate(procs: &[RawProc], used_bytes: u64, logical_cpus: u32,
    classify: impl FnMut(&RawProc) -> (Row, bool),
    is_main: impl Fn(&AppUsage, &RawProc) -> bool) -> (Vec<AppUsage>, GroupTotals)
// place.rs; classify_windows.rs adds the app id, classify_linux.rs the unit
pub struct Facts { pub pid: i32, pub ppid: Option<i32>, pub start: u64, pub ours: bool,
    pub window: bool, pub name: String, pub path: Option<String> }
pub enum Place { System, App(Row) }
pub fn places(procs: &[…], self_pid: i32, names: &mut dyn …) -> HashMap<i32, Place>
```

A refresh collects the facts, calls `places`, builds the `RawProc` list and calls
`aggregate`. `Place::System` becomes `Footprint::Unreadable`: its memory stays in the
system row by subtraction, as on macOS. `places` works in order of `(start, pid)`: parents
first, no recursion.

- `RawProc.start` and `ProcUsage.start_secs` hold the system's own start value, only
  compared for equality: `CreateTime` (100 ns units) or the start ticks of `/proc`.
- `via_host` is always false, so `quit_extra` is empty. `is_main` = the process has a
  window (§3.6), its row is not an own row, and the row was not made by rule 9 from a
  runtime that many programs share: `python*`, `pythonw*`, `java`, `javaw`, `node`,
  `deno`, `bun`, `electron*`, `dotnet`, `mono`, `ruby`, `perl`, `gjs`, `wine*`,
  `wscript`, `cscript`, `autohotkey*`, `qemu-system*` (a virtual machine). So the confirmation of such a row always lists its
  processes, with the note of §3.9; their windows are still asked first, which is gentler
  than the text.
- **Two programs in one shared runtime are never one row.** On Linux a script has the name
  of its file as the name of its process, and a Windows program in Wine has its own: that
  is then the name of the row (`name:blueman-applet`) and of the process in the list,
  instead of `python3.12`. The same goes for scripts of a shell. Without such a name, or
  when it runs twice, each tree of processes has its own row, with the pid of its first
  process: `exe:4242:/usr/bin/java`, "java (4242)". One tree alone keeps the plain key, so
  that a muted app stays muted. A tree that a rule gave to the program, such as the services
  of Wine, is no second one.
- **Every row but own rows has a `bundle_path`**, because `quit::execute` asks windows
  only for such rows. It holds the icon's source: a desktop file or
  `shell:AppsFolder\<AUMID>`, else the program, else the process name.

### 3.3 Reading on Windows

`NtQuerySystemInformation(SystemProcessInformation)` returns every process in one call,
with no handle, and with the **private working set**, the figure of Task Manager's
Processes tab.

| Part | Rule |
| --- | --- |
| Offsets on x64 (the `windows` crate hides some in `Reserved1`) | next entry 0; private working set 8; create, user, kernel time 32, 40, 48 (all `i64`); name length 56 (`u16`, bytes), pointer 64; pid 80; parent 88; session 100 (`u32`); working set 144 |
| `nt_windows::parse(buf: &[u8], base: usize) -> Result<Vec<NtProc>, NtLayout>` | Checks every offset and name pointer against the buffer, without `unsafe`. `const` assertions on the crate's struct (size 256 and the offsets outside `Reserved1`) stop the build if a crate update moves a field; the check in `new()` covers the others |
| Buffer | 1 MiB, kept: 300 processes with 5,000 threads need about 0.5 MB. On `STATUS_INFO_LENGTH_MISMATCH`: the returned size plus 64 KiB (room for programs that just started), at most 5 tries and 64 MiB, so it always ends |
| Check in `new()`, because Microsoft says this call may change | Our own entry: start equal to `GetProcessTimes`, and 0 < private ≤ working set |
| **Fallback**, for the whole run, if the call or the check fails (one `warn!`) | `CreateToolhelp32Snapshot`, `GetProcessTimes`, and `GetProcessMemoryInfo` with `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize` (Windows 10 or 11 22H2 with the update of September 2023). If that fails too, `new()` returns `Err` and the panel says the apps are unavailable, as today. Working set and commit are other numbers and never stand in |
| Once per `(pid, start)`, on a handle with `PROCESS_QUERY_LIMITED_INFORMATION`, closed at once | Path: `QueryFullProcessImageNameW`. App id: `GetApplicationUserModelId`, only below `WindowsApps`. `ours` = same session, same user SID, not SYSTEM, LOCAL SERVICE or NETWORK SERVICE, and not elevated unless Breathbar is. Any failure → not ours |
| Parent, pid | A parent younger than its child is dropped (reused pid). Pid 0 and a pid above `i32` are left out |
| CPU | `cpu_raw` on user + kernel time; CPU count = `GetActiveProcessorCount(ALL_PROCESSOR_GROUPS)` |

### 3.4 Reading on Linux

`/proc` with `std::fs`; from `libc` only `sysconf` (`_SC_CLK_TCK`, `_SC_PAGESIZE`,
`_SC_NPROCESSORS_ONLN`). `environ` and `cmdline` are never read.

| File | When | Use |
| --- | --- | --- |
| `stat` | every refresh, all | after the **last** `)`: state, parent, terminal (field 7), user and system ticks, start (field 22) |
| `statm` | every refresh, ours | memory = (resident − shared) × page size |
| `status`; `exe`, `cgroup` if ours | first sight, the next refresh (a launcher moves a new program into its unit), and when the name in `stat` changes (`exec`) | owner = first number of `Uid:`; path without ` (deleted)`; unit |

- `ours` = the uid is ours, and ours is not 0. The owner of the `/proc/<pid>` folder is
  not used: it is root for programs such as Chrome's helpers.
- The uid alone is not enough: many images run as uid 1000, which is also the first person
  of a computer. If Breathbar's own cgroup is below `/user.slice/user-<uid>.slice`, only
  processes below it are ours. A cgroup with the id of a container (64 hexadecimal digits:
  Docker, Podman, Kubernetes) is never ours, unless Breathbar runs in a container itself.
- Resident − shared is GNOME System Monitor's figure: no permission needed, no page
  counted twice. KDE and Resources show larger numbers. Swapped memory is not in it.
- State `Z` or `X`, or a file that is gone → `Footprint::Gone`. Another read error of
  `stat`, `statm` or `status` → not ours. A refused `exe` only means `path: None`: Chrome
  and Electron forbid it for the helpers that hold most of their memory.

### 3.5 Which row

First match wins. An own row is `own:exe:<path>` with no icon, as on macOS.

**Quit acts on the whole row.** So a wrong extra row costs little, and an unrelated program
in a row costs a person their work. Without good evidence a program gets a row of its own.
The parts of an app are its own program and folder, its helpers, its sandbox, and what these
started, as long as nothing started with it can be an app by itself. On Linux a unit alone
proves nothing: only the desktop makes units, so what Slack or Files opens stays in *their*
unit, also after they have ended.

| # | Rule | Windows | Linux |
| --- | --- | --- | --- |
| 1 | Not ours → **system** | §3.3 | §3.4 |
| 2 | Our own pid → Breathbar's row, key = app identifier | yes | yes; also a process whose program is the file in our own `$APPIMAGE` (it serves our files: without it we crash) |
| 3 | Helper → place of its nearest ancestor that is no helper; none → next rule | `msedgewebview2`, `conhost`, `crashpad_handler`, `steamwebhelper` (it owns Steam's windows) | `WebKit{Web,Network,GPU}Process`, `QtWebEngineProcess`, `bwrap`, `xdg-dbus-proxy`, `steamwebhelper`; the process that serves the files of an AppImage to its parent; a process of ours without path and window that has the name of that ancestor, or no entry of its own, while the ancestor is an app in the same unit and no terminal. The outermost helper of a Flatpak goes with its unit, and so does a named helper with only the system above it. A `bwrap` right below another one in a Flatpak → **system**: it is the first process of the sandbox, ignores `SIGTERM`, and takes all with it when it is ended by force. It ends by itself after the last program |
| 4 | Part of the system → **system** | names of §3.10 except `explorer.exe`; `%systemroot%\systemapps\`; any program below `%systemroot%` that has no window, is no terminal and has none above it | names of §3.10; every ancestor of a session program (marked in §3.10), because it started the session; a unit below `session.slice`. There `dbus.service`, `dbus-broker.service` and `xdg-desktop-portal*.service` also start apps (Files on Ubuntu; what a Flatpak or Snap opens): not system are a program with a desktop entry, one in a folder of its own outside `/usr`, and what these started |
| 5 | Inside the install folder of an ancestor that has a row → that row. **Not** for a process that has a window (§3.6) and another file name, without extension, than that ancestor: it goes on | yes; not for the tools of a Unix in one folder (`\usr\bin\` of Git and MSYS2, Cygwin's `bin`), unless a program started itself again | yes; not for the `Exec` of another entry, Steam's `reaper`, or Java below another program |
| 6 | Desktop entry by program or name → its row | – | §3.7 |
| 7 | Started by an app (the nearest ancestor with an entry, no terminal or editor, in the same unit), and not in a terminal that this app opened → that app's row, if nothing in its branch can be an app by itself (below). Else the branch is one program | – | yes |
| 8 | Its unit names an app **and** a second sign says the same → that row, but what looks after a game that the app left behind goes with the game | – | §3.7 |
| 9 | Its own program → `exe:<path>`; no path → `name:<name>`; a shared runtime → §3.2. **Own row** when a terminal or editor is above it, or names its unit, and it has no window | yes | yes; also in a terminal that any app opened. A service of Wine without an app above it goes with the one Windows program in its unit; with two → **system** |

Rules 5 and 7 let go of a program with its own window on purpose. Outlook starts Word from
its own folder; closing Outlook must not touch Word. Two rows for one app are a less exact
list; one row for two apps closes the wrong one. When in doubt, split. A program that
started itself again counts as having the window of the second copy: A → B without a window →
B with one is two rows, not one.

| Term | Meaning |
| --- | --- |
| Install folder | The program's folder, without a last `bin`. Shared folders do not count. Windows: drive root, `%systemroot%` and all below it, `Program Files` (both, and `Common Files`), `ProgramData`, the user's folder, Desktop, Documents, Downloads, `AppData` and its `Local`, `Roaming`, `Programs`, `Temp`, `Microsoft\WindowsApps`, `~\.cargo\bin`, `~\scoop\shims`, `ProgramData\chocolatey` and its `bin`. Linux: `/`, `/opt`, `/tmp`, home, `~/.cargo/bin`, and every `bin`, `sbin`, `lib`, `lib64`, `libexec`, `games`, `share`, library folder (`lib/x86_64-linux-gnu`, also its `libexec`) and `kf5` or `kf6` of KDE in them, of the system or of `~/.local`. Steam's `ubuntu12_32`, `ubuntu12_64` and `steamrt64` count as one folder |
| Steam game | A program below `steamapps/common/<game>/`, or below `compatibilitytools.d/<tool>/` (GE-Proton): rules 5 and 6 never join it to a row outside that folder |
| Branch (rule 7) | The process that the app started, and all below it, but not below another app |
| Can be an app by itself (rule 7) | In this order: a window whose program is not named like the app (an unknown window, §3.6, counts as none); another desktop entry; a Steam game, Java below a program that is not Java, or a folder of its own that is neither the app's, nor named like it, nor in a `libexec`; Wine; Steam's `reaper` and Wine's services. The first one gives the branch its row. With it are what cannot be an app, Wine with Wine, and programs of the same folder without a window. So `lutris-wrapper` and Proton are in the row of their game: ending them ends the game. Two programs with windows in one branch (Battle.net and its game) are two rows, and what looks after both is in the **system** row: ending it would end both. `srt-bwrap` and `pv-adverb`, which make the container of Steam's runtime, count as parts only. In a Flatpak or Snap only a game, Java and Wine count, and files of the person |
| What an app is made of (rule 7) | What a shell with the name of the app's script starts, what an AppImage has inside, and what the `bwrap` of a Flatpak starts is the app itself. So is a process with the name of the app, or one of the app that runs itself again (as programs with web pages do), and what leads to it: an updater, `zypak-helper` |
| In a terminal (rule 7) | The process, or one between it and the app, has a controlling terminal, and the app has none or another one: the panel of Dolphin or Kate, or a terminal that no list has |
| Second sign (rule 8) | One of: a program of the Flatpak or Snap (in an editor only `/app/` or its own `/snap/` folder); the pid in the name of the unit (`app-gnome-<id>-<pid>.scope`); a name like that of the entry's program or of the last part of its id (all words of the shorter one: `gnome-terminal-server`, `Terminal`); the oldest process of the unit, when neither it nor the entry has a name (`python3 main.py`), but not for a terminal. Never in a `vte-spawn-*.scope` |
| `<path>` in Windows keys | Lower case; the Windows folder as `%systemroot%`; no version folders (`app-1.0.9012`, `131.0.2903.86`: optional `app-` or `v`, then digits with at least one dot); package folders as `<name>_<publisher>`. So a muted app stays muted after an update |
| `bundle_id` | Windows: the program's file name in lower case (`code.exe`), which `is_dev_host` compares; the AUMID is only extra data, for name and icon. Linux: the entry id; the key is the same in lower case. Own rows: none |
| AppImage | A program in `/tmp/.mount_*` gets `name:<file name>`: that folder changes at every start |
| Terminals and editors, Windows | windowsterminal, cmd, powershell, powershell_ise, pwsh, mintty, conemu, conemu64, alacritty, wezterm-gui, hyper, tabby, warp, code, code - insiders, vscodium, cursor, windsurf, zed, devenv, studio64, idea64, pycharm64, webstorm64, goland64, clion64, rider64, phpstorm64, rubymine64, datagrip64, rustrover64 |
| The same, Linux entry ids, any case | org.gnome.Terminal, org.gnome.Console, org.gnome.Ptyxis, org.kde.konsole, org.kde.yakuake, xfce4-terminal, mate-terminal, qterminal, terminator, com.gexperts.Tilix, guake, kitty, Alacritty, com.mitchellh.ghostty, org.wezfurlong.wezterm, foot, dev.warp.Warp, code, code-insiders, codium, cursor, windsurf, dev.zed.Zed, android-studio, com.google.AndroidStudio, `jetbrains-*`, `com.jetbrains.*`, com.visualstudio.code, com.vscodium.codium, code_code, lxterminal, tilda, tabby, com.raggesilver.BlackBox, com.system76.CosmicTerm, io.elementary.terminal, deepin-terminal, xterm, debian-xterm; also every entry with `TerminalEmulator` or `IDE` in its `Categories` |
| Name, Windows | The package's display name (`AppInfo::GetFromAppUserModelId`), else `FileDescription` (first language in `\VarFileInfo\Translation`), else, or above 64 characters (a sentence, not a name), the file name without `.exe` |
| Name, Linux | `Name[ll_CC]`, `Name[ll]`, `Name` for the language of `LC_ALL`, `LC_MESSAGES` or `LANG`, else the file name |

The lists are from memory; a missing name only means a less exact row. Names are cached.

### 3.6 Windows that can be asked to close

The sampler and quit use the same function, so the confirmation and the action agree.

| | Windows | Linux |
| --- | --- | --- |
| Function | `top_windows::list() -> Vec<TopWindow { hwnd: isize, pid: i32 }>` | `x11::list() -> Vec<X11Window { id: u64, pid: i32 }>` |
| Source | `EnumWindows` | `x11-dl`: `_NET_CLIENT_LIST` of the root |
| Counts when | visible, no owner, and not a tool window (`WS_EX_TOOLWINDOW` without `WS_EX_APPWINDOW`) | it has `_NET_WM_PID`, a `WM_CLIENT_MACHINE` equal to this computer's name, and `WM_DELETE_WINDOW` in `WM_PROTOCOLS` (without it the window manager may cut the program off) |
| Special | A disabled window (`IsWindowEnabled` is false: it waits for its own dialog) counts for its pid but is never sent `WM_CLOSE`. `ConsoleWindowClass` never counts: closing a console ends its programs and nobody asks. An `ApplicationFrameWindow` belongs to the pid of its child window from another process; with no such child it does not count (`store_app_pid` of SPEC-0031 §3.8) | the list is empty unless GTK itself runs on X11 (`gdk::Display::backend()`, read once at start on the main thread), which SPEC-0033 makes the default. So this code never starts XWayland, and native Wayland windows are never in the list |

`x11.rs` has its own connection, behind a mutex (SPEC-0031 reads the app in front through
GTK's). Xlib's default error handler ends the program, and a window can vanish at any
time. So `x11.rs` installs a handler once, after GTK: it ignores errors of our connection
and passes on all others.

### 3.7 Desktop entries

Folders: `$XDG_DATA_HOME/applications`, each `$XDG_DATA_DIRS/applications`, both Flatpak
export folders, `/var/lib/snapd/desktop/applications`. The first file with an id wins. The
index is read again when the modification time of a folder changes.

| Part | Rule |
| --- | --- |
| `parse(id, file, text, langs) -> Option<DesktopEntry { id, file, name, program, script, bare, no_display, dev_host }>` | `None` for `Hidden=true`, `Terminal=true` or a type other than `Application`. `program` = the first word of `Exec` after `env A=B`, found through `PATH`, links resolved. Shells, `env`, `python*`, `perl`, `ruby`, `node`, `java`, `gjs`, `mono`, `wine*`, `flatpak`, `snap`, `pkexec` and `sudo` never identify an app. `script` = the program starts with `#!`; `dev_host` = §3.5, terminals and editors |
| By program | The same file, or inside the entry's install folder, unless that folder holds the programs of several entries. If the entry's program is a script in a shared folder (`/usr/bin/firefox`): also a program with its name (`/usr/lib64/firefox/firefox`), unless a person keeps it in their home, or one in a folder of the system with its name (`/usr/lib64/libreoffice/…`). A shared runtime or shell counts by the name of the script it runs, or as a part of the entry's folder; a process without a path by its name. The name of a script says nothing when two entries have it (`start.sh` of GOG), or when it runs in a terminal and the entry's script is a file that a person keeps. Several entries: first those whose `Exec` has no argument but field codes (`bare`), then those without `NoDisplay`, then by id. So LibreOffice is one row, and Chrome is not named after one of its web apps |
| By unit | Only with a second sign (§3.5). The last part of the cgroup path with one of these forms, `\x2d` decoded: `app[-<launcher>]-<id>-<random>.scope`, `app[-<launcher>]-<id>[@…].service`, `app-<id>.slice`, `snap.<snap>.<app>….scope` (id `<snap>_<app>`). A path below `/snap/<name>/` says more than the unit of another app. The id counts only when an entry exists |

### 3.8 Icons

Limits, cache and command of SPEC-0011 §3.4 stay. `None` shows today's glyph; no new tile.

| | Windows | Linux |
| --- | --- | --- |
| Thread | one lasting `icons` thread that called `CoInitializeEx` (apartment); Microsoft advises against the UI thread | main thread, as GTK needs |
| Source | `SHCreateItemFromParsingName(bundle_path)` as `IShellItemImageFactory`, `GetImage(40 × 40, SIIGBF_ICONONLY)`: the same for programs and packages | `Icon=` of the desktop file: a path (`Pixbuf::from_file_at_scale`) or a name (`IconTheme::default()` with the Flatpak icon folders added, `lookup_icon(name, 40, FORCE_SIZE)`, `load_icon`). Not a desktop file → `None` |
| PNG | `GetDIBits` gives BGRA; the pure `to_rgba(&mut [u8])` swaps channels, makes an image with no alpha opaque, and divides by alpha unless a channel is larger than its alpha; `png` encodes | `save_to_bufferv("png")` |

### 3.9 Quit

Planner, phases, times, tracker and command are those of SPEC-0014. The contract of PR 67
is used as it is: `QuitError::NoApp`, `QuitInputs.no_app`, `quit_shown`, `record_shown`.

| Situation | Confirmation | What happens |
| --- | --- | --- |
| Row with a window of §3.6 | `quit.confirm.app` | each such window is asked; nothing else is touched |
| … and it is gone at the click | – | `NoApp`, nothing touched; the next confirmation lists the processes |
| No window, Windows | list and `endsNow` | the listed processes end in one step |
| No window, Linux | list and `mayLose` | the listed processes get `SIGTERM` |
| Still running after 5 s, confirmed again | `quit.force.body` | `TerminateProcess` or `SIGKILL` |

`gui(job)` runs on the command's worker thread and waits for no program. `gui` = the pids
with a window, `acted` = accepted messages; a disabled window counts as a refusal; if all
windows refuse, the result is `Failed`.
With `force = true` it returns an empty result: every target is ended directly, with no
escalation thread. **A reused pid is never hit:** `AppOs` keeps, for one request, what
`state()` opened.

| | Windows | Linux |
| --- | --- | --- |
| `gui` | `PostMessageW(WM_CLOSE)` to each window of a pid in `job.pids`, listed just before; an elevated window refuses | `_NET_CLOSE_WINDOW` to the root (source 2, a user action), then `XSync` |
| `state` opens | `OpenProcess` with terminate, limited query and synchronize rights; std `OwnedHandle` (`Owned<HANDLE>` is not `Send`) | `pidfd_open` through `libc::syscall`; `OwnedFd` |
| … then checks | start time, still running, `ours` (§3.3), `IsProcessCritical` false | start ticks, state, `Uid:` |
| `Gone` | invalid pid, other start, finished | `ESRCH`, other start, `Z`, `X` |
| `NotOwned` | anything else; pid ≤ 4 | anything else; pid ≤ 1 |
| `kill` | `TerminateProcess(handle, 1)` for `Term` and `Kill` | `pidfd_send_signal` |

`kill` for a pid that this request did not open returns `NotOwned` and does nothing.
`SysProcs` only reads the state, for quits in progress; its `kill` always refuses. There
is no fallback to `kill()`: every supported Linux has both calls (kernel 5.3).

**`quitNote`:** `quit_note: Option<QuitNoteDto>` (`MayLose`, `EndsNow`), left out of the
JSON when `None`; `quitNote?: "mayLose" | "endsNow"` in `ipc.ts`. Set when `quit_asks_app`
is false; always `None` on macOS. Only when it is there, the panel adds
`quit.note.<value>` after the list, and for `endsNow` uses the title `quit.force.title`,
the button `quit.force.ok` and the `danger` look. If it appears, changes or goes away
while the first confirmation is open, the confirmation closes: nobody confirms words that
just changed.

**The click acts on what was on screen.** On Windows ending a program cannot be undone, and
a new snapshot can arrive between the last paint and the click. So `quit_app` gets an
optional `seq`: that of the snapshot the page had painted when the person confirmed. Off
macOS the page always sends it. The tracker keeps the records of the last 4 snapshots and
uses the one with that `seq` for `asks_app` and for the allowed `(pid, start)` pairs. An
unknown or missing `seq` gives `NoApp`: nothing is touched, and the panel gets the new list.
The row does not go on the `no_app` list of SPEC-0014 §3.5. A row that is missing in that
snapshot is on screen with its last data (SPEC-0011 rule 8), so the newest older record of
it counts. A force ignores `seq`: the first request bounds it. On macOS the page does not
send it and nothing changes.

**A request covers its whole row** (`quit/whole_row.rs`, off macOS only). There a window can
belong to a helper, and a process joins or leaves a row with its window (rules 5 and 7).

| | Rule |
| --- | --- |
| First request | Its processes are those that the snapshot on screen had in the row. Asked or ended are only those that are still in it. After "its windows will close" only the processes that had a window then are asked. After a list each named one that has a window is asked, and then none is ended: gentler than the text said, never harsher |
| "Has closed" | Every process of the request is gone. One that cannot be read counts as running |
| Force | Ends the processes of the first request that are in the row in the newest data, nothing else. If something still runs but not in this row, the answer is `Failed` and nothing is ended |
| Moved | A process that has a place in another row is let go for good: its new row speaks for it. Not so the app itself: the processes that had a window in that snapshot, and those that no other process of the row started. When they are elsewhere, the app went behind the one that started it. It has not closed, whatever ended beside it |
| Row not in the panel | `quitRunning` has the keys of requests that are not done and have no row in the panel, also after the two minutes in which a row offers to end them. The panel then says that processes still run. Without the key such a row has closed, whatever its last phase was. Never sent on macOS, where the last phase decides as before |

Many Windows apps only hide near the clock when their window closes; after 5 s the row says
so and offers "End task…".

### 3.10 Never quit

`check` uses the row key: file name without `.exe` and without case on Windows; file name,
else the 15-character process name, on Linux. Pids ≤ 4 (Windows) or ≤ 1 (Linux), our key
and our pid are always denied. System owners never have a row (rule 1), and `state()`
refuses them again. The names are from memory. In the Linux names, those before the first
semicolon are the session programs of rule 4: desktops and window managers, with which the
session ends.

One list per system answers two questions. **Part of the system** (rule 4): every name but
`explorer`; no row, so nothing to quit. **Never quit**: every name; on Linux compared without
case, and also with the ids of desktop entries. A name of 15 characters is a cut longer name
only when the file of the process does not say its whole name: `cosmic-settings` is an app.

| | Denied (`*` = prefix) |
| --- | --- |
| Windows names | explorer, csrss, wininit, winlogon, services, lsass, smss, svchost, dwm, sihost, taskhostw, fontdrvhost, ctfmon, audiodg, conhost, dllhost, runtimebroker, applicationframehost, shellexperiencehost, startmenuexperiencehost, searchhost, searchapp, textinputhost, logonui, lockapp, securityhealthsystray, msmpeng, system, registry, memory compression |
| Windows folder | every normal row below `%systemroot%\`, except cmd, powershell, powershell_ise, notepad, mspaint, mstsc, snippingtool, charmap. An own row there (`ping` in a terminal) can be ended |
| Linux names | gnome-shell\*, gnome-session\*, startplasma\*, kwin\*, cinnamon\*, mate-session, xfce4-session, lxqt-session, lxsession, cosmic-session, cosmic-comp, budgie-\*, gala, Xorg, sway, Hyprland, labwc, niri, i3, openbox, bspwm, awesome, qtile, river, wayfire, plasma_session, fluxbox, icewm\*, jwm, enlightenment, enlightenment_start, herbstluftwm, xmonad\*, dwm, fvwm\*, spectrwm, wmaker, compiz, metacity, weston, startdde, dde-session\*, deepin-kwin\*, ukui-session\*, ukui-kwin\*, ukwm; systemd\*, (sd-pam), dbus-daemon, dbus-broker\*, gdm-\*, xinit, startx, mutter\*, gsd-\*, cosmic-panel, cosmic-applet\*, cosmic-bg, cosmic-osd, cosmic-launcher, cosmic-app-library, cosmic-workspaces, cosmic-notifications, cosmic-settings-daemon, cosmic-idle, cosmic-greeter\*, Xwayland, plasmashell, ksmserver, kded5, kded6, csd-\*, mate-panel, mate-settings-daemon, marco, xfce4-panel, xfwm4, xfdesktop, xfsettingsd, lxqt-panel, lxpanel, wingpanel, ksecretd, pipewire\*, wireplumber, pulseaudio, xdg-desktop-portal\*, xdg-document-portal, xdg-permission-store, at-spi\*, ibus-\*, fcitx5, gvfsd\*, polkit\*, gnome-keyring-daemon, kwalletd\*, ssh-agent, gpg-agent |

### 3.11 Texts

Two new base keys, never shown on macOS, then overrides (SPEC-0030 §3.5). Other keys keep
the base text.

| Key | English | pt-BR |
| --- | --- | --- |
| `quit.note.mayLose` | Anything unsaved may be lost. Save it first. | O que não foi salvo pode se perder. Salve antes. |
| `quit.note.endsNow` | This happens at once, and anything unsaved is lost. | Isso acontece na hora, e o que não foi salvo se perde. |
| **Windows** `app.system` | Windows (system) | Windows (sistema) |
| `apps.systemNote` | Windows itself, programs of other users or run as administrator, and virtual machines such as WSL and Docker. The value is approximate. | O próprio Windows, programas de outros usuários ou abertos como administrador, e máquinas virtuais como WSL e Docker. O valor é aproximado. |
| `quit.hover`, `quit.confirm.ok` | Close | Fechar |
| `quit.action`; `quit.confirm.title` | Close {app}; Close {app}? | Fechar {app}; Fechar {app}? |
| `quit.confirm.app` (Linux too) | Its windows will close, just like when you click the X. If the app asks about unsaved work, it will ask now. | As janelas dele vão fechar, como quando você clica no X. Se o app costuma perguntar sobre o que não foi salvo, vai perguntar agora. |
| `quit.confirm.processes.one`; `.other` | Breathbar will end this process:; Breathbar will end these {count} processes: | O Breathbar vai finalizar este processo:; O Breathbar vai finalizar estes {count} processos: |
| `quit.status.quitting` | Closing… | Fechando… |
| `quit.status.stillRunningProcesses` | {app} is still running. Some apps stay near the clock after their window closes. | {app} ainda está em execução. Alguns apps ficam perto do relógio depois que a janela fecha. |
| `quit.status.failed` | Couldn't end {app}. Try Task Manager. | Não consegui finalizar {app}. Tente pelo Gerenciador de Tarefas. |
| `quit.force.open`; `.ok`; `.title` | End task…; End task; End {app}? | Finalizar tarefa…; Finalizar tarefa; Finalizar {app}? |
| `quit.error.notOwned` | Windows doesn't let Breathbar close this app. It may belong to another user or run as administrator. | O Windows não deixa o Breathbar fechar este app. Ele pode ser de outro usuário ou ter sido aberto como administrador. |
| `quit.error.noApp` | {app} has no open window to close. Use Close again to see the processes that will end. | {app} não tem uma janela aberta para fechar. Use Fechar de novo para ver os processos que vão encerrar. |
| `quit.error.failed` | Couldn't close {app}. If it is asking something, answer in its window. If it runs as administrator, close it there. | Não consegui fechar {app}. Se ele está perguntando algo, responda na janela dele. Se foi aberto como administrador, feche por lá. |
| **Linux** `app.system` | Linux (system) | Linux (sistema) |
| `apps.systemNote` | The system itself, programs of other users, and containers. The value is approximate. | O próprio sistema, programas de outros usuários e contêineres. O valor é aproximado. |
| `quit.status.failed` | Couldn't end {app}. Try your system monitor. | Não consegui encerrar {app}. Tente pelo monitor do sistema. |
| `quit.error.notOwned` | The system doesn't let Breathbar close this app. It may belong to another user. | O sistema não deixa o Breathbar encerrar este app. Ele pode ser de outro usuário. |
| `quit.error.noApp` | {app} has no window that Breathbar can close. Use Quit again to see the processes that will end. | {app} não tem uma janela que o Breathbar possa fechar. Use Sair de novo para ver os processos que vão encerrar. |

### 3.12 Dependencies, cost and privacy

| System | Crates, all already in `Cargo.lock` through Tauri |
| --- | --- |
| Windows | `windows` 0.62.2 with `ApplicationModel`, `Wdk_System_SystemInformation` and, with the prefix `Win32_`: `Foundation`, `Graphics_Gdi`, `Security`, `Storage_FileSystem`, `Storage_Packaging_Appx`, `System_Com`, `System_Diagnostics_ToolHelp`, `System_ProcessStatus`, `System_RemoteDesktop`, `System_SystemInformation`, `System_Threading`, `System_WindowsProgramming`, `UI_Input_KeyboardAndMouse`, `UI_Shell`, `UI_WindowsAndMessaging`; `png` 0.18.1 (icons) |
| Linux | `libc` 0.2.192, `gtk` 0.19.0 (icons), `x11-dl` 2.21.0 (§3.6) |

Budget: ≤ 50 ms per refresh (0.2% of one core every 30 s, NFR-1). The existing line with
`took=` is `debug`, which a preview does not write. So one new `info` line per run, compiled
off macOS only, after 20 refreshes: `processes: median refresh … ms, … readable, …
unreadable`. Logs hold counts, never names, paths or keys. Nothing
leaves the computer.

## 4. Acceptance criteria

[all] = tests on macOS, Windows and Linux in CI; [Windows], [Linux], [macOS] = that job
only; [real] = a person on a real desktop.

- [ ] AC-1 [macOS]: The tests of `group()` pass unchanged; no row's JSON has `quitNote`.
- [x] AC-2 [all]: The Windows parser reads a made-up two-process buffer; a cut buffer, a
      bad next offset or a name pointer outside it gives `Err`, never a panic.
- [ ] AC-3 [Windows]: For the test process, start and parent equal the documented calls
      and private memory is within 20% (two reads, moments apart); the fallback finds it
      too.
- [x] AC-4 [all]: `stat` with spaces and `)` in the name, `statm`, `status` and each unit
      form of §3.7 parse as written; broken text gives `None`.
- [ ] AC-5 [Linux]: The test process has its path, start and memory; pid 1 is not ours.
- [x] AC-6 [all]: Each rule of §3.5 has a test per system. Also: Chrome with children is one
      row; `node` under an editor or terminal is an own row; a windowed program from a
      terminal is not; a Steam game is not Steam; a WebView2 helper is in its app's row; a
      cycle of parents ends. Word started by Outlook, an IDE started by JetBrains Toolbox, a
      game below `GOG Galaxy\Games` and a game started by Lutris are not in the starter's
      row once they have a window (before that, §3.9 protects them), and `soffice.bin` stays
      with `soffice.exe`. A renderer with `path: None` below
      Chrome is in Chrome's row: with an app unit, without one, and when Chrome was started
      from a terminal, whose unit it then has. A renderer with `path: None` in the unit of
      VS Code is in VS Code's row. Never in the row of the app that started them, whether
      their windows are known or not: a game of Lutris, Prism Launcher or Steam (also with
      Proton and GE-Proton), what Slack, Files, Discord or the portal opens, a `tmux` that a
      closed terminal left. Two programs in one Python, Java or Electron have two rows, and
      containers have none. `/usr/bin/nautilus` in `…/session.slice/dbus.service` has
      its own row; a program without a desktop entry there is system.
- [x] AC-7 [all]: Every row but own rows has a `bundle_path`. A process with a window there
      has `main_exe`, except in a row that rule 9 made from a shared runtime (§3.2). A new
      version of Discord or of a store app keeps its key.
- [ ] AC-8 [all]: Every name of §3.10 is denied, on Linux also cut to 15 characters; so
      are Breathbar and an unlisted program below `%systemroot%`. `notepad`, `chrome`,
      `own:` `ping`, `nautilus` are not. `gdm-wayland-session` above `gnome-session-binary`
      and a `bash` above `sway` are in the system row. A process whose program is our
      `$APPIMAGE` is in Breathbar's row and is denied.
- [ ] AC-9 [Windows] [Linux]: A child of the test is `Alive` with its start, `Gone` with
      another; `kill` ends it, but gives `NotOwned` for a pid that was not opened. A
      system process is `NotOwned`.
- [ ] AC-10 [Windows] [Linux]: With fake windows: a row with a window gets close requests
      and no signal; a vanished window gives `NoApp` and no signal; a row without one
      signals exactly the listed pids; force signals only pids of the first request. A
      request with the `seq` of an older snapshot never signals a pid that only a newer one
      has, and gives `NoApp` when the older one said that the app would be asked and its
      window is gone; so does a request with an unknown `seq`. A program that got its own
      row since the first request is neither asked, ended nor waited for. "Has closed" needs
      every process of the request gone, also when the window belongs to a helper, a list
      had one with a window, the row left the panel, or the app moved to another row and a
      part of it ended.
- [x] AC-11 [all]: `quitNote` is absent with a window; without one it is `endsNow`
      (Windows), `mayLose` (Linux), absent (macOS). Panel: the sentence shows, `endsNow`
      changes title and button, a change closes the confirmation; without the field the
      markup equals today's. A `python3` row with a window lists its processes.
- [x] AC-12 [all]: The texts of §3.11 pass the override rules of SPEC-0030 §3.5.
- [ ] AC-13 [all]: `to_rgba` handles straight, premultiplied and missing alpha. [Windows]
      `notepad.exe` and [Linux] a PNG named in a test desktop file give a 40 × 40 PNG.
- [ ] AC-14 [real]: Windows 10 and 11: a browser, an editor, a chat app and a store app
      have one row each, right name and icon; three processes are within 10% of Task
      Manager's "Memory (active private working set)".
- [ ] AC-15 [real]: Windows: Paint, or the Notepad of Windows 10, with unsaved work asks
      first; an app that hides near
      the clock gets "End task…"; a program run as administrator has no row; Word opened
      from an Outlook attachment stays open when Outlook is closed.
- [ ] AC-16 [real]: GNOME and KDE: Firefox, a Flatpak, a Snap or AppImage, and a command
      in a terminal have the right rows, names and icons. Files opened from the dock on
      Ubuntu 24.04 has a row. A browser opened from a chat app, a game, a `tmux` left by a
      closed terminal and each program in Python are not in another program's row.
- [ ] AC-17 [real]: X11: an editor with unsaved text asks first. A Wayland window: the
      confirmation lists processes and says that unsaved work may be lost.
- [ ] AC-18 [real]: Panel closed for 11 minutes after the start: the line of §3.12 says
      ≤ 50 ms.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1, AC-11 | `processes::tests`, `host_tests`; `apps_tests::{macos_has_no_quit_note, quit_note_per_system}`; Vitest `quit-confirm.test.tsx` | yes |
| AC-2, AC-3 | `nt_windows::tests::{two_processes, rejects_broken_buffers}`; `live_windows::{self_entry_matches_documented_calls, fallback_finds_self}` | yes |
| AC-4, AC-5 | `procfs_linux::tests::{stat_with_parentheses, units}`; `live_linux::self_process` | yes |
| AC-6, AC-7 | `classify_windows::tests` (with `split`, `stable_path_table`), `classify_linux::tests` (with `units`, and the trees of real desktops in `trees`: rows, and whom "Quit" asks or ends, with and without known windows), `runtime::tests`; `desktop_linux::tests::{exec_program, bare_entry_wins, localized_name}` | yes |
| AC-8 | `system_names_{windows,linux}::tests` (the lists against the table of §3.10), `deny_windows::tests::{names, windows_folder}`, `deny_linux::tests::{names, cut_names}` | yes |
| AC-9, AC-10 | `quit::live_ci`: `{ends_own_child, other_start_is_gone, unopened_pid_is_refused, system_processes_are_not_ours}` and real windows (`--ignored live_ci`); `quit::{tests_other_systems, tests_whole_row}`; `quit::state_rules`, `close_rules`, `x11::live_ci` | yes |
| AC-12, AC-13 | override tests of SPEC-0030; `icons::{rgba, desktop_icon, render}::tests`, `icons::render::live_ci` (in `xvfb-run`) | yes |
| AC-14 to AC-18 | steps in [`docs/test-preview.md`](../test-preview.md) | no |

All GTK checks are in one test function, because GTK works only on the thread that called
`gtk::init`. Without a display that test fails; it does not skip. The asserts with macOS
texts in `tray/view_health_tests.rs` get `cfg(target_os = "macos")`, and a new test checks
the same rows with `Catalog::text(Some("windows"), …)` and `Some("linux")` on every system.
Live tests signal only children that they started. Documents in the same pull request:
change rows in SPEC-0005, 0011 and 0014, `requirements.md` (FR-30 to FR-32),
`metrics-collection.md`, `test-preview.md`, a devlog entry.

## 6. Risks and open questions

- **Nothing here ran on Windows or Linux.** The calls were type-checked for both systems
  from a Mac on 2026-12-25. Not verified: the offsets inside `Reserved1`, the name lists,
  the unit names of KDE, Snap and Konsole tabs, the `shell:AppsFolder` form, the alpha
  format of `GetImage`, our X11 error handler beside GTK's, whether Xlib needs
  `XInitThreads` first, the cost per refresh.
- A native Wayland window always gets `SIGTERM`; the text says it. D-Bus is the next step.
- **Flatpak windows on X11** may report a pid from inside the sandbox. It is normally in
  no row, so the row gets `mayLose`. If it matched another app's process, the wrong window
  would be asked.
- **Names on Linux.** An app of a shared Electron without a unit of its own (Arch with Sway
  or i3) is "electron (4242)": only its command line says more, and that is not read. A
  package whose script has another name than its program and folder (ONLYOFFICE) has the
  program's name when another app opened it. Java as the main program of a Flatpak has a row
  beside the one of its sandbox.
- **Programs in a container** (also Toolbx and Distrobox) count as the system. So do a
  person's services outside their slice, such as one of `systemd` with `User=`.
- A program that an app starts, without a window that is known, an entry or a folder of its
  own, counts as a part of that app. A player from `/usr/bin` without an entry would be one.
  An editor that gives each tool a terminal (Emacs) has own rows for them.
- **What nobody can end here.** The first process of a Flatpak's sandbox, and what looks
  after two games at once, are in the system row. They end by themselves after the last
  program. That a `bwrap` below a `bwrap` is this process comes from the source of bubblewrap.
- A terminal without an entry (Sway, a program from an archive) is no known terminal: what
  runs in it has rows of its own, but not own rows.
- The key of a runtime's row changes when a second program starts in it (§3.2): a muted
  `node` can then notify again.
- `health::runaway` knows terminals and editors by the list only, not by their categories.
- Without app units (older Cinnamon, Xfce) grouping relies on desktop entries and parents.
  A Windows program whose parent has exited gets a row of its own.
- **What a request does not know.** The process list is up to 2 s old: a program whose
  window opened within that time can still be in its starter's row when that is ended. A
  process that started after the first question is not part of the request, so a row can say
  "has closed" while a new one runs. A native Wayland window without a desktop entry is never
  seen, so its program stays in the starter's row and is ended with it.
- **Window managers are known by name only.** The window named by `_NET_SUPPORTING_WM_CHECK`
  would tell more, but its owner need not say its pid (Fluxbox does not). One that is not in
  §3.10 has a row, and ending it ends the session.
- WSL counts as "Windows (system)", which can then look large. Suspended store apps show 0
  in Task Manager and a value here. Some have no known window while minimised, and then
  get the "at once" text.

## 7. Verification

### Processes and rows (§3.2 to §3.5, §3.7)

On 2026-12-25, on the branch `spec/0032-processes`, on a Mac. **Nothing ran on Windows or
Linux yet**: their code is type-checked and linted for its system. "Pass" means on the Mac;
the same test runs on the other two with the first CI run. "Open: CI" means that only a real
system can show it.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1, first part | Pass | the tests of `group()` have no diff. All 609 tests of the foundation are still there; 793 pass with the half of quit and the two reviews below |
| AC-2 | Pass | `nt_windows::tests::{two_processes, rejects_broken_buffers, pids_that_are_left_out, our_own_entry_must_agree}`: the buffer cut at every length, wrong next offsets, pointers, times and base address |
| AC-3 | Open: CI | `processes::live_ci` on Windows: `own_entry_matches_the_documented_calls` (also after taking 64 MB), `the_whole_list_matches_the_documented_calls` (parent, session, name, memory of every readable process), `a_small_buffer_grows`, `whose_processes` |
| AC-4 | Pass | `procfs_linux::tests`, `units_linux::tests` (every form of §3.7, escapes, paths) |
| AC-5 | Open: CI | `processes::live_ci` on Linux: `self_process` (memory against `RssAnon`, before and after taking 64 MB), `constants_match_getconf`, `the_system_is_not_ours` |
| AC-6 | Pass | `classify_windows::tests`, `classify_linux::tests` (one test per rule, and every case of the criterion), `classify_linux::tests::trees` (whole process trees, below), `known_linux::tests`, `runtime::tests`, `apps_linux::tests`, `desktop_linux::tests`, `install_{windows,linux}::tests`, `place::tests`, `hosts_{windows,linux}::tests` |
| AC-7 | Pass | `every_row_but_own_rows_has_a_bundle_path` (both), `assemble::tests::windows_that_can_be_asked`, `an_update_keeps_the_key`, `stable_path_table` |
| AC-8, its rows | Pass | `classify_linux::tests::{rule_4_the_system, rule_2_breathbar_and_its_appimage}`. The names and "denied" are in the other half |
| AC-14, AC-16, AC-18 | Real computers | boxes in [`docs/test-preview.md`](../test-preview.md) |

14 parts of the rules and parsers were changed one at a time (who is let go, nested desktops,
games, helpers, Explorer, own rows, the next offset, the last `)`, shared runtimes, version
folders, reading the folders again): at least one test failed for each. Three were not
noticed at first; their tests were made sharper.

**Process trees of real desktops** (`classify_linux_{tree,game,opened,together}_tests.rs`). Each
checks every row and whom "Quit" asks or ends, once with the known windows and once with
none, as on Wayland: GNOME; KDE; a desktop without units; a closed terminal with `tmux`
left; terminals outside the list; two containers; two Python programs; two apps on one
Electron; Lutris; Prism Launcher from a package, a Flatpak and a home folder; Bottles;
Steam with a native game, Proton and GE-Proton; Slack → Firefox, Files → LibreOffice,
Discord → ONLYOFFICE, the portal → an app; a Snap; an AppImage; Steam and Heroic as Flatpaks;
Steam with its windows in a container; Heroic with orphans of Wine; Battle.net with a game;
Lutris closed and opened again; the Minecraft launcher; the terminal in Dolphin; two games of
GOG; two virtual machines; Docker Desktop. The trees come from the
source and documentation of these programs, not from a running system.

After the review of 2026-12-25 each of its corrections was taken out once, 58 in all: at
least one test failed for each. Twelve were not noticed at first; eleven got a test, and one
turned out to do nothing and was removed. The second review did
the same with 20 parts of its own rules. Six were not noticed at first: two did nothing and
were removed, and the other four are noticed now. It also printed the rows of Windows
Terminal with Git Bash and WSL, Visual Studio with two programs under test, Epic with
Fortnite, Office and Docker Desktop: only those of Git Bash were wrong.

**What else the CI computers check** (`processes::live_ci`): Windows: `FileDescription` of
three programs, a `ping` below `cmd` gets its own row and leaves with it. Linux: a program
called `a) S 1 (b`, a program whose file was deleted, one that ended and waits for its
parent, one that becomes another through `exec`, one that hides its path as Chrome's helpers
do, two scripts and two Python programs (each has a row of its own), the desktop entries of
the computer. Both: one busy second is about one core, the number of rows, the cost of a
refresh.

**Not proven:** everything on a real desktop. Above all: the lists of terminals, editors and
system programs; the unit names of KDE, Snap, Konsole and Ptyxis tabs (taken from the
documentation and source of systemd, GLib, KDE, Flatpak and snapd); that a Flatpak program
shows itself as `/app/…` to programs outside; the display name of a store app; the cost on
a slow computer. Also: that the portal's unit is below `session.slice`; the scopes of COSMIC;
that a game of Steam has `reaper` and Proton above it as the tests say; which programs on
Windows start themselves again before they show a window.

### Windows, icons and quit (§3.6, §3.8 to §3.10)

On 2026-12-25, on the branch `spec/0032-quit`, on a Mac. **Nothing of this ran on Windows
or Linux yet**: the code for them, tests included, is type-checked and linted
(`scripts/check-other-systems.sh`, no warning). "Pass" means on the Mac; the CI jobs of the
other two systems repeat it.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 (`quitNote`) | Pass | `macos_has_no_quit_note`; SPEC-0030 §3.2: no text, bundle or release file changed |
| AC-8 (what is denied) | Pass | `deny_windows::tests::{names, windows_folder}`, `deny_linux::tests::{names, cut_names}`: each name in up to six forms of a key; `system_names_{windows,linux}::tests::the_spec_has_the_same_names` reads the table of §3.10 itself. The grouping parts are in the other half |
| AC-9 | Open: CI | rules: `state_rules::tests` pass. `quit::live_ci` ends children of the test, and asks about every service of the computer without touching it |
| AC-10 | Open: CI | `quit::tests_other_systems`, 9 tests, and `quit::tests_whole_row`, 13 tests with a second row, with fake windows, pass on the Mac; also `only_a_row_out_of_sight_is_named_as_running` and Vitest `quit-flow.test.ts`, `quit-other-systems.test.tsx`. `quit::live_ci` repeats the main ones with real windows (Windows) and real signals (Linux), `x11::live_ci` with a test that plays the window manager |
| AC-11 | Pass | `apps_tests::{quit_note_per_system, a_row_that_cannot_be_asked_has_the_note_of_its_system}`; Vitest `quit-other-systems.test.tsx`; `quit-confirm.test.tsx` unchanged |
| AC-12 | Pass | the override tests of SPEC-0030; each text of §3.11 compared with the locale files by a script |
| AC-13 | Open: CI | `rgba::tests`, `desktop_icon::tests` pass. `icons::render::tests` draws Notepad's icon on Windows and a PNG on Linux; `icons::render::live_ci` a name of the icon theme |
| AC-15, AC-17; icons in AC-14, AC-16 | Real computers | boxes in [`docs/test-preview.md`](../test-preview.md) |

13 changes were made to the rules, one at a time (which snapshot a click names, how many are
kept, what a force needs, owner, critical process, ended process, folder and cut names, computer name, tool
windows, the form of the alpha). Twelve made a test fail at once; the last one did after its
test was made stricter.

Tests on macOS: Rust 609 before, 636 after, 16 ignored both times; Frontend 1,007 before,
1,021 after. No test was removed or changed; the fake system and the fake panel of the
quit tests gained one field and two functions.

After the two reviews of the same day (§9: whole row, one list of names) the Rust tests are
755 and the Frontend tests 1,042. In both reviews the rules of the whole row were taken out one
at a time, 14 and 15 changes. Each made a test fail, two of them only after a test was added.

**Not proven:** that apps react to the request as they do to their X button; the shell's
form of alpha; the error handler beside GTK's in the real app; every name of §3.10.

## 8. Implementation log

### Processes and rows (§3.2 to §3.5, §3.7)

**2026-12-25.** More files than §3.1 had, each for one thing:

| File in `processes/` | Content |
| --- | --- |
| `assemble.rs` (pure) | places and figures → `ProcessSnapshot`; `main_exe`; the line of §3.12 |
| `install_{windows,linux}.rs` (pure) | install folder, the path in a key |
| `system_names_{windows,linux}.rs` (pure) | the names of §3.10, for rule 4 and for `quit/deny_*.rs` |
| `units_linux.rs` (pure), `apps_linux.rs` | units → ids; the index of desktop entries and its folders |
| `owner_windows.rs`, `names_windows.rs` | the token of a process; the name of a program |
| `known_linux.rs` (pure) | what one process says about itself: name, entry, unit, sandbox, Wine, Java |
| `started_linux.rs` (pure) | rules 7 and 8 |
| `below_linux.rs` (pure) | the children of each process |
| `runtime.rs` (pure) | shared runtimes, and one row per tree |
| `classify_linux_{unit,tree,game,opened,together}_tests.rs`, `classify_windows_split_tests.rs` | the tests of the rules by theme |

- **Parents and helpers.** `Walk` fills the places oldest first and drops a parent that is
  not older than its child. That alone makes a cycle impossible, so there is no hop limit.
- **What the tests found while writing:** the outer `bwrap` of a Flatpak has only
  `systemd --user` above it, so rule 3 put it in the system row; a Steam game came back to
  Steam's row through rule 6; a desktop opened in a window (`sway` in a terminal) turned that
  terminal into a part of the session.
- **One design for Linux after the review.** Most of its findings had one cause: a unit was
  proof of being the same app. Now a program needs evidence of its own (§3.5), and who
  started it is asked before the unit. A list of exceptions for each launcher was the other
  way; it would have been wrong for every launcher that is not in it.
- **Found while writing the trees:** the program inside a Flatpak went with the game that
  it had started; Java from an app's own folder came back through rule 5; a snap's program in
  the unit of another app joined that app; the process that serves the files of an AppImage
  had a row of its own, and ending it would have crashed the app; a tool of Steam's own was
  taken for a game.
- **Cost of rule 7.** It asked about each process of a branch for each other one, and looked
  at all processes to find a branch. With 300 processes below one app a debug build needed
  1.8 s for the places, and now 0.4 s, with more rules; 1,500 in small branches 230 ms and
  80 ms. A release build was not measured.
- **Quit on Linux** gets `stat()` and `uid()` from `procfs_linux.rs`, on Windows `ours()`
  from `ffi_windows.rs`: the sampler and quit ask the same question.
- **Files that macOS compiles:** `processes/mod.rs` (new `mod` lines with `cfg`, all off for the
  app on macOS; one
  `cfg_attr` for the other systems is gone) and `processes/aggregate.rs` (one such line moved
  from the enum to its variant). No line that macOS runs has changed.

### Windows, icons and quit (§3.6, §3.8 to §3.10)

- **Pure rules, thin calls.** `close_rules.rs` (which window counts and for whom),
  `quit/state_rules.rs` (alive, gone, not ours; only "alive" lets a request act),
  `icons/rgba.rs`, `icons/desktop_icon.rs`. Whatever is unknown is "not ours".
- **One request, one set of handles.** `AppOs` holds what `state` opened; the last answer
  for a pid counts, so after a "no" there is nothing left to end. `SysProcs` cannot end
  anything.
- **The whole row.** `whole_row.rs` makes `RowInfo.whole`, and only `row_info_at` calls it.
  `follow` runs for each snapshot of the open panel and before a force.
- **`seq`.** The tracker keeps `(seq, rows)` of 4 snapshots; `shown()` is the newest, as
  before. `row_info_at` is only used off macOS. The page takes the `seq` after the frame that
  drew it, not when it arrives.
- **Tests that need a program to end** start one themselves (`test_child.rs`): the test
  program again on Windows, `sleep` on Linux. It is ended when the test ends.

Problems found while building:

| Problem | Solution |
| --- | --- |
| A window list that cannot be read looked like "no window", and the processes would have been ended | `try_list` and `ask_to_close` give `None`, the request fails and nothing is touched |
| Windows ignores the two lowest bits of a pid, so `OpenProcess(pid + 1)` opens the process `pid` | `GetProcessId` of the handle must be the pid that was asked for |
| An icon of which nothing was drawn has no alpha, and would have become a black square | An image of only zeros is no icon |
| Desktop entries have names such as `org.gnome.Shell.desktop`, which no file name of §3.10 matches | Desktop ids are compared too (§9) |
| Rows depend on windows, so a game that had none at the first question was ended with its starter by the second one, although it had its own row by then | A force ends only what is still in the row |
| "Watched" were only the processes with a window. Steam's belong to a helper: the force ended the helper, and the row said that Steam has closed. In a list with one window the others were forgotten | The whole row is watched, and is what the force can end |
| An app near the clock can be in the row of the app that started it. Its old row left the panel, which then said "has closed" | `quitRunning` |
| It said so again when a process of that app ended (the one that drew the window), and two minutes after the request | The app itself is never let go, and a request stays while something of it runs |
| A row that left the panel while it said "still running" kept saying so after the app had closed | Off macOS the panel knows from `quitRunning` that it has |
| A name cut to 15 characters can be the whole name of another program | Cut names count only when the row has nothing but the process name |

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-25 | §3.5, rule 3 (Linux): a helper whose nearest other ancestor is in the system row follows its unit: the place of the helper above it in that unit, else the next rules | The outer `bwrap` of a Flatpak has only `systemd --user` above it. The app's row would be without it, and without helpers that have no other parent |
| 2026-12-25 | §3.5, rules 3, 5 and 7: a helper's window counts as a window of the program it works for | Steam's windows belong to `steamwebhelper`; without this Steam itself has none |
| 2026-12-25 | §3.5, rule 4 (Linux): the ancestors of a session program are not marked when one of them belongs to an app | `sway` opened in a window from a terminal must not hide the terminal |
| 2026-12-25 | §3.5, rule 5: a process with a window never joins an own row | Quit asks windows only outside own rows (§3.2), so an own row would end it at once |
| 2026-12-25 | §3.5, rule 5 (Linux): not for a program that is the `Exec` of another entry than that of the row. Rule 6: a neighbour in the folder is let go as in rule 5; a Steam game never joins an entry outside its folder | A native Wayland window is unknown (§3.6), and an IDE is still no part of JetBrains Toolbox. The rest closes a way back into the row that rule 5 has just refused |
| 2026-12-25 | §3.5, rule 7: with several processes in the unit of a terminal whose parent is outside, only the oldest is the host | A server that outlived its shell has its parent outside too |
| 2026-12-25 | §3.5, rule 8 (Windows): the look for a terminal above stops at `explorer` | After `explorer .` in a terminal, what is opened from that folder window is no program of the terminal |
| 2026-12-25 | §3.5: own rows are named after the file, without `.exe`. The folder of an AppImage file is no install folder. `~/bin`, `~/Applications`, `~/Desktop`, `~/Documents`, `~/Downloads`, `/snap` are shared folders. A program in `/tmp/.mount_*` in a terminal has the key `own:name:<file name>` | As on macOS; AppImages of any maker lie side by side; its folder is new at every start |
| 2026-12-25 | §3.2: the shared runtimes also match `nodejs`, `mono-sgen*`, `gjs-console*`, `ruby<n>`, `perl<n>` | These are the names of the programs behind `node`, `mono`, `gjs`, `ruby` and `perl` on some systems |
| 2026-12-25 | §3.7: all parts of the cgroup path are looked at, the last one first, not only the last. Also `dbus-<n>-<id>@<n>.service` (dbus-broker, Fedora), `snap.<snap>.<app>.service`. The launcher in the name is optional, so both readings are tried. A linked folder is not entered; files are read up to 256 KiB, folders 6 deep | GNOME Terminal's tabs are below its unit; the id counts only when an entry exists, so trying more is safe |
| 2026-12-25 | §3.7: the programs that never identify an app also include `electron*`, `gapplication`, `busybox` and the other names of §3.2, asked before and after links are resolved. `DesktopEntry` has `no_display` and no `icon` | `/snap/bin/firefox` is a link to `snap`; the icon is read from the file when it is asked for (§3.8) |
| 2026-12-25 | §3.5, names: Linux also follows `LANGUAGE`, as the rest of Breathbar. For a person who reads English the plain `Name` comes before a later language | `Name` is the English one by custom, and few files have `Name[en]` |
| 2026-12-25 | §3.4: a process that is gone, or whose `stat` cannot be read, is left out instead of `Footprint::Gone`. A `cgroup` that cannot be read only means no unit | It counts in no total either way |
| 2026-12-25 | §5: the live tests are `processes::live_ci`, one file per system | SPEC-0030 runs all of them by that name |
| 2026-12-25 | §3.5, rules 7 and 8 (Linux): who started a program is asked first, and its unit counts only with a second sign. What an app starts is a part of it only if nothing in the branch can be an app by itself. This replaces the line above on the oldest process of a unit; the own row of a terminal, rule 8 until now, is a part of rule 9 | Only the desktop makes units, so Firefox opened from Slack, LibreOffice from Files and a `tmux` left by a closed terminal were in a row that "Quit" ends as one |
| 2026-12-25 | §3.5, rule 7: an unknown window no longer matters for letting go. A window, an entry, a game, Java or a folder of its own is enough, whatever is known of the starter | The windows of Lutris and Prism Launcher are not known on Wayland, and their games were in their rows. AC-6 had a tick, but its test gave Lutris a known window |
| 2026-12-25 | §3.5: tools in `compatibilitytools.d` count as Steam games, and `reaper`, Proton and Wine's services go with their game. Steam's three program folders are one | GE-Proton lies in Steam's own folder. Ending what looks after a game ends the game |
| 2026-12-25 | §3.2: programs in one shared runtime have a row each, by the name of the script or by tree. The list shows the script's name. `deno`, `bun`, `wscript`, `cscript` and `autohotkey*` are runtimes too | "python3.12" four times told nobody what would end |
| 2026-12-25 | §3.5, install folder: `libexec` below `lib/<arch>-linux-gnu`, and `kf5` and `kf6`, are shared. A folder with the programs of several entries belongs to none of them (§3.7) | On Debian and Kubuntu all services of KDE were in one row, "Portal" |
| 2026-12-25 | §3.5, rule 4: apps started by `xdg-desktop-portal*.service` are not system, nor is what they started | What a Flatpak or Snap opens stays in the unit of the portal |
| 2026-12-25 | §3.4: `ours` also needs the person's own slice, and no container. §3.11: the note of the system row names containers | Many images run as uid 1000, and two containers with `node` were one row |
| 2026-12-25 | §3.5: five more terminals, and every entry with the category `TerminalEmulator` or `IDE` | In a terminal that was not in the list, all that ran there was one row with it |
| 2026-12-25 | §3.5, rule 5 (both systems): the first copy of a program that starts itself again counts as having the window of the second | The copy without a window joined the starter's row, and the one with a window followed it |
| 2026-12-25 | §3.5, install folder (Windows): `~\.cargo\bin`, `~\scoop\shims`, `ProgramData\chocolatey` and its `bin` are shared | They hold a small starter for each program |
| 2026-12-25 | §3.7: an entry whose program is a script is also found by the name of the script or of its folder; the path of a snap says more than the unit of another app. §3.5, rule 3: `QtWebEngineProcess`; a helper without a path needs a second sign; the process that serves an AppImage | `/usr/bin/firefox` is a script on Fedora, and the program is `/usr/lib64/firefox/firefox`. A password manager hides its path as the helpers of a browser do |
| 2026-12-25 | §3.5, rule 3 (Linux): the first process of a Flatpak's sandbox is in the system row | It does not hear `SIGTERM`, so after 5 s "Quit" offered to force it, and that ends all in the sandbox: a game that has a row of its own too |
| 2026-12-25 | §3.5, rules 7 and 8 (Linux): what leads to the app itself is the app; what a closed launcher left behind goes with its game; two windows in one branch are two rows, and what looks after both is system | Steam in a Flatpak and the Minecraft launcher went into the row of the game they had started. "Quit" of a new Lutris ended the game of the old one. Battle.net's row had its game in it |
| 2026-12-25 | §3.5, rule 9 (Linux): a service of Wine without a parent goes with the one Windows program in its unit | Wine starts every program so that it loses its parent. "services.exe" and "wineserver" had rows of their own, and ending one ended a game that nobody had named |
| 2026-12-25 | §3.5, rule 7 (Linux): what runs in a terminal that an app opened is no part of it. §3.4: `stat` also gives the terminal | "Quit" of Dolphin, or of a terminal in no list, ended what ran in its shell |
| 2026-12-25 | §3.5: `srt-bwrap` and `pv-adverb` are parts only | Steam shows its windows from a container today, and they had a row "pv-adverb" |
| 2026-12-25 | §3.7: a script's name that two entries have, or that a person's own entry has while it runs in a terminal, says nothing | Every game of GOG starts with `start.sh`, and so do many projects |
| 2026-12-25 | §3.2: `qemu-system*` is a runtime | Two virtual machines were one row, and "Quit" pulled the plug of both |
| 2026-12-25 | §3.5, rule 5 (Windows): the tools of Git, MSYS2 and Cygwin are no part of the shell beside them | `vim` in Git Bash was in the row "bash" |
| 2026-12-25 | §3.9: a window list that cannot be read gives `Failed`, and nothing is touched | It is not the same as no window. Going on would end a program that could have asked about unsaved work |
| 2026-12-25 | §3.9: a known `seq` with no record of the row up to it gives `Failed`, not `NoApp` | The contract of SPEC-0014 §3.5 for a row that left the panel |
| 2026-12-25 | §3.9: a request covers its whole row, and only what is in the row in the newest data can be ended. A window that opened since the text was read is not asked | A row changes with the windows. The old rule, the processes with a window and what they started, ended programs of other rows and missed the app behind a helper |
| 2026-12-25 | §3.9: new field `quitRunning`; a request for a row that is missing in its snapshot uses the last record of that row, and what cannot be read is not "closed" | The panel must not say "has closed" about something that runs |
| 2026-12-25 | §3.9, "Moved": the app itself is what had a window or was started by nothing else in the row, instead of "all of them are elsewhere". A request outlives its two minutes while something of it runs | A second review: one process that ended was enough for "has closed" |
| 2026-12-25 | AC-6: programs with a window, not "never" | Without a window rule 5 puts them in the starter's row, and nothing better is known then |
| 2026-12-25 | §3.9, Windows: the pid of the opened handle is compared too | `OpenProcess` ignores the two lowest bits of a pid |
| 2026-12-25 | §3.10, Linux: also denied are the desktop ids `org.gnome.shell*` and `org.freedesktop.impl.portal.*`, and an id whose last part is a name of the table. A cut name counts only for a row that has just a process name | A row with a desktop entry has the id as its key, so the table alone would not match it. Otherwise `cosmic-settings` would be denied as a cut `cosmic-settings-daemon` |
| 2026-12-25 | §3.10, Linux: also `plasma_session` and the session programs of Fluxbox, IceWM, JWM, Enlightenment, herbstluftwm, xmonad, dwm, FVWM, spectrwm, Window Maker, Compiz, Metacity, Weston, Deepin and UKUI | The session ends with its window manager, and every open app with it. Without a name such a program had a row like an app |
| 2026-12-25 | §3.5, rule 4, and §3.10: one list per system instead of two copies. Rule 4 also takes a name of 15 characters for a cut one only when the file does not say more | COSMIC Settings was always in the system row, as a cut `cosmic-settings-daemon`. The lists were compared before and after: no name is gone |
| 2026-12-25 | §3.10, Windows: a `bundle_path` below `Windows` at the top of a drive is denied like `%systemroot%\` in the key | A second way to notice a program of Windows |
| 2026-12-25 | §3.8: `to_rgba` is in `icons/rgba.rs`; an image of only zeros is no icon; no icon is read from a network share (`\\server`) or for a bare name; the `icons` thread answers window messages | Tests on every system; no black square; no network use; the rule for a COM apartment |
| 2026-12-25 | §5: the tests for real computers are in modules named `live_ci`, not `live_windows` and `live_linux`, and run with `--ignored live_ci`. The check of the icon theme starts a process of its own | SPEC-0030 §3.7. GTK works only on the thread that started it |
| 2026-12-25 | AC-15 names Paint, or the Notepad of Windows 10 | The Notepad of Windows 11 [keeps unsaved text and closes without a question](https://blogs.windows.com/windows-insider/2023/08/31/new-updates-for-snipping-tool-and-notepad-for-windows-insiders/) |
