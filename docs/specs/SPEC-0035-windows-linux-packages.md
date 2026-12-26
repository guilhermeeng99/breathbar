# SPEC-0035: Windows and Linux, notifications, launch at login and preview packages

| Field | Value |
| --- | --- |
| Status | Implemented (real computers open). Approved in autonomous mode, 2026-12-25 |
| Milestone | M7 |
| Requirements | FR-67, FR-68, FR-50, FR-51, FR-60, FR-65 (not yet off macOS), NFR-6, NFR-12 |
| Related ADRs | ADR-0012, ADR-0005, ADR-0009, ADR-0011 |
| Depends on | SPEC-0030 (rules, files, texts, CI jobs), SPEC-0031 (`Sample.epoch` off macOS), SPEC-0033 (start, single instance), SPEC-0034 (`open_url`) |
| Branch / PR | [72](https://github.com/guilhermeeng99/breathbar/pull/72), step 8 of [SPEC-0030](SPEC-0030-windows-and-linux-foundation.md) §3.8 |
| Created / Done | 2026-12-25 / — |

## 1. Summary

This spec makes Breathbar something a friend can install on Windows or Linux. It adds
notifications and "open at login" there, a workflow that builds unsigned preview
packages, a safe way for the owner to publish them, and guides for the people who test.
Macs read one address to find updates; nothing here may ever change what it answers.

## 2. Scope

**In scope:** notifications; launch at login (the `Run` key on Windows, an XDG autostart
file on Linux); a true text in place of in-app updates; x64 packages (NSIS per user,
AppImage, `.deb`) and the workflow `preview.yml`; the owner's steps for a pre-release
and the guard on "latest"; two install guides, a tester's checklist and the bug form.

**Out of scope**
- In-app updates, a joint release and paid signing (SPEC-0030 §2).
- A portable `.exe`: without a Start menu shortcut, Windows shows no notification.
- What an ordinary start shows, and the single-instance rule: SPEC-0033.

## 3. Design

### 3.1 Notifications

Policy and limits do not change (SPEC-0015): a title, a body, no sound.

- **Attribution** (`notify/deliver.rs`). The `set_application` block of `setup_live`
  moves, unchanged, to `fn register_attribution(app: &AppHandle)`, which is empty off
  macOS. A `tap` opens the panel.
- **Sleep** (SPEC-0030 §3.4), compiled off macOS and in tests only.
  `NotifyPolicy::restart_streaks(&mut self)` sets `live_since`, `calm_since` and every
  `cool_since` to `None`; the `armed` flags and the ledger stay.
  `Notifier::note_epoch(&mut self, epoch: u32)` calls it when the number changes; the
  first call only stores it. `tray/publisher.rs` passes `state.latest.epoch` just before
  `observe`.
- **Ledger folder.** `Notifier::load` uses `local_state_dir` of SPEC-0030 §3.6.

| | Windows | Linux |
| --- | --- | --- |
| Sender | The identifier, which the installer also puts on the Start menu shortcut. Run from `target\release`, it is PowerShell | The program name, `breathbar` |
| Sound | Silent (`<audio silent="true"/>`) | We ask for none; the desktop may add its own. Not verified |
| Icon | The app's | The app's with the `.deb`; perhaps a generic one with the AppImage: accepted |
| Click | Only while the toast is on screen, not later from the notification centre | Where the server reports it |
| Nothing appears when | Notifications are off, "Do not disturb" is on, or the app runs as administrator | There is no session bus or no notification server |

The plugin hides delivery errors, so `notify: delivered` in the log means "handed to the
system". The tray icon always shows the same state; it is the fallback.

### 3.2 Launch at login

The contract of SPEC-0016 stays: the system is the source of truth, we store no flag,
and nothing registers without a click. The trait, `map_status`, the commands and the
React states do not change. The raw numbers are 0 off, 1 on, 2 needs approval.

| File in `src-tauri/src/login_item/` | Content |
| --- | --- |
| `service.rs` | `cfg(target_os = "macos")` on the `objc2` imports, `SmAppService`, `raw_error`, `open_login_items` and `MainBundle`; `mod platform` by `#[path]` for the other two. The last line of `from_env` becomes `platform::from_system()` off macOS. The trait and the debug fake are shared |
| `run_key.rs`, `autostart.rs` | The pure rules: `cfg(any(windows, test))` and `cfg(any(target_os = "linux", test))` |
| `service_windows.rs`, `service_linux.rs` | The thin calls: `PlatformService` (it holds the program and the value name or file, so tests use others), `from_system() -> (Box<dyn LoginService>, bool)` (true means unavailable), `open_login_items()` |
| `mod.rs` | `packaged_exe`, off macOS and in tests. `is_available`, `BundleInfo` and `availability` get `allow(dead_code)` off macOS |
| `apply.rs` | `LoginItemState::launch_packaged(svc, available)` off macOS; `launch` gets the same `allow`. `lib.rs` calls one or the other at the same place |

**Which program.** Read once at start, because after a package update `/proc/self/exe`
ends in " (deleted)":

```rust
// kind: tauri::utils::platform::bundle_type(); exe: std::env::current_exe();
// appimage: $APPIMAGE. Nsis, Deb → exe. AppImage → appimage, if absolute. Else None.
pub fn packaged_exe(kind: Option<BundleType>, exe: Option<PathBuf>,
                    appimage: Option<PathBuf>) -> Option<PathBuf>
```

`None`, or a path that is not UTF-8, gives the existing state `unavailable`, as in any
build that is not a package.

**The two systems.** Windows uses `windows-registry` 0.101 (default features), always
under `CURRENT_USER`; Linux uses `std::fs` and `atomic_file`, no crate.

| | Windows | Linux |
| --- | --- | --- |
| Where | Value `Breathbar` (`REG_SZ`) in `Software\Microsoft\Windows\CurrentVersion\Run`. The name must equal `productName`: the uninstaller deletes the value with that name | `autostart/io.github.guilhermeeng99.breathbar.desktop` in `$XDG_CONFIG_HOME`, or in `$HOME/.config`. A relative variable is ignored. `autostart::path(config_home, home: Option<OsString>) -> Option<PathBuf>` |
| Content | `"<exe>" --login` | `[Desktop Entry]` with `Type=Application`, `Name=Breathbar`, `Exec="<exe>" --login`, `TryExec=<exe>`, `Icon=breathbar`, `Terminal=false` |
| Built by | `run_key::command(exe: &str) -> Option<String>`: `None` when the path has a `"` or the command is over **260** UTF-16 units, the limit Microsoft documents | `autostart::entry(exe: &str) -> Option<String>`: `None` when the path has a quote, a backtick, `$`, `\`, `%` or a control character. Escaping has two layers, not worth it for such rare names. Spaces are fine |
| `status` | `run_key::status(run: Option<&str>, approved: Option<&[u8]>, exe: &str) -> isize`: **0** when the value is missing or its quoted path is not ours (case ignored); **2** when it is ours and Windows turned it off (below); else **1** | `autostart::status(text: Option<&str>, exe: &str) -> isize`: **1** when the quoted program of `Exec` is ours; **0** for no file, another path, `Hidden=true` (KDE writes it) or `X-GNOME-Autostart-enabled=false` (older tools). Never 2 |
| `register` | `create(Run)`, then `set_string` | `write_atomic`. `TryExec` makes a deleted AppImage a silent no-op at the next login |
| `unregister` | `remove_value`; "not found" is a success | Delete the file; the same |
| `open_login_items()` | `open_url("ms-settings:startupapps")`; a failure is logged, and the note already names the place in words | Does nothing: there is no such page. `login-item-switch.tsx` draws the button for `(approval \|\| error) && OS !== "linux"` |

- **Turned off by Windows.** Task Manager and Settings write the value `Breathbar` in
  `Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run`. Microsoft
  does not document it; the rule is the one of the `auto-launch` crate: 12 bytes, and
  one of the last 8 is not zero, means off. Missing, another length or all zero counts
  as on. We read it and **never write it**.
- **Errors.** While reading, "not found" (`0x80070002`) is normal; any other error is
  logged and counts as missing. A failed write is `RawError { sm_domain: false, code }`,
  which the switch shows as `failed`; a path that cannot be written gives code 206 and a
  log line.
- **The package in the log.** `from_system` writes one line, for example `login item:
  package Nsis, available`. The two checks of §3.6 wait for it: only a packaged program can
  show that the bundler wrote its kind into it.

**`--login`.** `LOGIN_ARG`, and what a start with it does, are in `start.rs` (SPEC-0033
§3.7): nothing opens. macOS never reads it.

### 3.3 Updates

`updater/env.rs` does not change: off macOS it answers `Unavailable(NotBundled)`, with
no plugin and no thread. Off macOS, `updates-group.tsx` does not draw the "once a day"
switch and "Check now", which would promise what does not happen. The status line stays,
with the text below.

### 3.4 Texts

Overrides under `windows` and `linux` (SPEC-0030 §3.5). No base text changes.

| Key | Windows, en / pt-BR | Linux, en / pt-BR |
| --- | --- | --- |
| `notify.storageCritical.body` | Only {available} left. Your PC may freeze and cannot update. / Restam só {available}. O PC pode travar e não consegue se atualizar. | Only {available} left. Programs may stop working or fail to save. / Restam só {available}. Programas podem parar de funcionar ou não conseguir salvar. |
| `notify.storageCritical.bodyNoValue` | the same without the first sentence | the same without the first sentence |
| `notify.critical.title` | Your PC is overloaded / Seu PC está sobrecarregado | Your computer is overloaded / Seu computador está sobrecarregado |
| `notify.critical.generic` | Your PC has no room to spare, so everything may slow down. / O PC está sem folga e tudo pode ficar lento. | Your computer has no room to spare, so everything may slow down. / O computador está sem folga e tudo pode ficar lento. |
| `notify.runaway.title` | {app} is weighing on your PC / {app} está pesando | {app} is weighing on your computer / {app} está pesando |
| `settings.notifications.hint` | Up to 3 a day. Windows also controls this in Settings › System › Notifications. / Até 3 por dia. O Windows também controla isso em Configurações › Sistema › Notificações. | Up to 3 a day. Your system's settings also control this. / Até 3 por dia. As configurações do sistema também controlam isso. |
| `loginItem.label` | Start with Windows / Iniciar com o Windows | base text |
| `loginItem.hint` | Breathbar opens by itself when you sign in. / O Breathbar abre sozinho quando você entra no Windows. | Breathbar opens by itself when you log in. / O Breathbar abre sozinho quando você inicia a sessão. |
| `loginItem.needsApproval` | Windows is keeping Breathbar from opening by itself. Turn it on in Settings › Apps › Startup. / O Windows está impedindo que o Breathbar abra sozinho. Ative-o em Configurações › Aplicativos › Inicialização. | never shown |
| `loginItem.openSettings` | Open Startup settings / Abrir Inicialização | never shown |
| `loginItem.error` | Couldn't change that. Try again, or turn it on in Settings › Apps › Startup. / Não consegui mudar isso. Tente de novo ou ative em Configurações › Aplicativos › Inicialização. | Couldn't change that. Try again. / Não consegui mudar isso. Tente de novo. |
| `update.unavailable.dev` | This is a preview and it doesn't update itself. Download the new version from the releases page on GitHub. / Esta é uma prévia e não se atualiza sozinha. Baixe a versão nova na página de versões do projeto no GitHub. | the same |

`update.auto.label`, `update.auto.hint` and `update.unavailable.translocated` go on the
list of texts never shown off macOS. The Portuguese names of the Windows pages are not
confirmed; the checklist asks for it.

### 3.5 Bundle configuration

The `bundle` object of the two files of SPEC-0030 §3.6:

| Key | `tauri.windows.conf.json` | `tauri.linux.conf.json` |
| --- | --- | --- |
| `targets` | `["nsis"]` | `["appimage", "deb"]` |
| `icon` | `icons/icon.ico`, `icons/icon.png` | the four PNG files of the base |
| `publisher`, `copyright` | `Guilherme Passos`, `Copyright (c) 2026 Guilherme Passos` | same |
| `homepage` | the `repository` of `Cargo.toml` | same |
| `shortDescription` | Tells you, in plain words, why your computer feels slow. | same |
| other | `windows.nsis`: `installMode: "currentUser"`, `languages: ["English", "PortugueseBR"]`. `windows.webviewInstallMode`: `downloadBootstrapper`, `silent: true` | `category: "Utility"`, `linux.deb.section: "utils"`, `linux.deb.depends: ["libwebkit2gtk-4.1-0 (>= 2.40)"]` |

Without `publisher` (the name in `LICENSE`), Windows shows `github`, the second word of
the identifier; SmartScreen still says "Unknown publisher" for an unsigned file. Without
`shortDescription`, the `.deb` uses the text of `Cargo.toml`, which says "Mac". 2.40 is
the WebKitGTK version Tauri is compiled for; the CLI adds the other dependencies. The
Windows installer needs no administrator and uses `%LOCALAPPDATA%\Breathbar`.

### 3.6 The workflow `preview.yml`

`on: workflow_dispatch` only; `permissions: contents: read` and no other; `shell: bash`.
No `secrets.`, no `environment`, no cache (the Mac jobs need the shared 10 GB). Actions
have the SHA pins already used in this repository. It creates no tag and no release. The
60 minutes are a guess.

| Job | Runs on | Steps |
| --- | --- | --- |
| `windows` | `windows-2025`, 60 min | checkout, bun, node, Rust; `scripts/preview/version.sh`; `bun install --frozen-lockfile`; `bun tauri build --bundles nsis --config preview.conf.json -- --locked`; `scripts/preview/smoke-windows.ps1`; upload `preview-windows` (1 day) |
| `linux` | `ubuntu-24.04` with the container below, 60 min | `apt-get` first; the same with `--bundles appimage,deb`; upload `preview-linux` (1 day) |
| `check-linux` | the same image, clean, 15 min | `scripts/preview/smoke-linux.sh` on the downloaded files |
| `collect` | `ubuntu-24.04`, 10 min, needs the three | `scripts/preview/collect.sh`; upload `breathbar-preview` (30 days: time for the owner to publish or drop it) |

| Script in `scripts/preview/` | What it does |
| --- | --- |
| `version.sh` | Takes X.Y.Z of `package.json` and writes `preview.conf.json`: `{"version": "X.Y.Z-preview.N"}`, N being `github.run_number`. Settings, the log and the file names then say which preview it is. No tracked file changes |
| `smoke-windows.ps1` | Installs with `/S`. Checks the program, the Start menu shortcut, and `Publisher` and `DisplayVersion` in the uninstall key of `HKCU`. Starts it with `--login`, waits up to 30 s for `Breathbar <v> started` and the line of the package (§3.2) in the log, and stops it. Writes the `Run` value, uninstalls with `/S`, and checks that program and value are gone |
| `smoke-linux.sh` | Installs the `.deb` with `apt-get`, which proves the declared dependencies. `ldd` finds every library, and the highest `GLIBC_` symbol in `objdump -T` is at most 2.35. Starts both packages in turn under `xvfb-run` and `dbus-run-session` with an empty `HOME`, and waits for the same line. The AppImage runs with `--appimage-extract-and-run`, because containers have no FUSE |
| `collect.sh` | Demands exactly `Breathbar_<v>_x64-setup.exe`, `Breathbar_<v>_amd64.AppImage` and `Breathbar_<v>_amd64.deb`. Checks the first bytes (`MZ`; `ELF` with `41 49 02` at offset 8; `!<arch>`). Writes `SHA256SUMS.txt` and `BUILD.txt` (version, commit, address of the run) |

- **Container:**
  `ubuntu:22.04@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f`
  (the image index on 2026-12-25). A program needs at least the glibc it was built with,
  and 22.04 has 2.35. GitHub retires its `ubuntu-22.04` runner on 2027-04-17. Renew the
  digest by hand.
- **`check-linux`** first installs, with `--no-install-recommends`, only `xvfb xauth dbus
  binutils file`, and nothing from the build list: a library missing from the `.deb` must
  make this job fail.
- **apt list of the build:** `ca-certificates curl wget file git unzip xz-utils build-essential
  pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
  libdbus-1-dev`. The first run settled it: nothing was missing.
- **Known weakness:** Tauri downloads its AppImage tools with no checksum, one of them
  from a moving release. The job prints the SHA-256 of `~/.cache/tauri/*`. Accepted for
  previews, which hold no secret; not for a joint release.
- GitHub starts such a workflow only once its file is on `main`: the first real run
  comes after the merge, and fixes come in a second pull request.

### 3.7 From the artifacts to a friend (owner)

Workflow artifacts need a GitHub login and expire. So the owner publishes a
**pre-release**, by hand, when the owner decides; agents never do it.

```bash
gh auth switch                                     # the admin account
gh workflow run preview.yml --ref main
gh run list --workflow preview.yml --limit 1       # wait for green; note the run id
scripts/preview/prerelease.sh draft <run-id>       # prints the tag, e.g. preview-7
# open the draft on GitHub and read it
scripts/preview/prerelease.sh publish preview-7    # asks you to type the tag
gh auth switch                                     # back
```

Then send friends the link. Do not use GitHub's web form: one box left unticked is the
accident the script prevents. A preview is never edited: publish a new one, and delete
the old one with `scripts/preview/prerelease.sh delete preview-6`.

**The guard.** Macs read `releases/latest/download/latest.json`, and `install.sh`
follows `releases/latest`. GitHub never gives "latest" to a draft or a pre-release. On
top of that:

1. The tag `preview-<N>` does not start `release.yml` (`v*`), and `install.sh` refuses a
   latest tag that is not `vX.Y.Z`.
2. `draft` accepts only a successful `Preview` run of `main`, started by hand, whose
   number gives the tag. It checks `SHA256SUMS.txt`, and that `BUILD.txt` names the
   run's commit. It refuses a tag that exists. It creates the release with
   `--draft --prerelease --latest=false --target <commit>`. `gh` keeps the draft when an
   upload fails; `draft` then stops and prints the `delete` command for that tag.
3. `publish` refuses another tag form, a release that is not a draft and a pre-release,
   and any list of files other than the five expected, so no `latest.json` and no
   `.sig`. GitHub must report every file as `uploaded` and larger than 0: after a failed
   upload it can keep a name with no file. It needs a terminal and the typed tag; no
   variable skips that. It runs
   `gh release edit <tag> --draft=false --prerelease --latest=false`.
4. `check` runs before and after `publish`, and alone at any time. It reads what a Mac
   reads: the latest tag is `vX.Y.Z`; `latest.json` downloads, has that version, and has
   exactly the keys `darwin-aarch64` and `darwin-aarch64-app`. If the latest tag has the
   form `preview-<N>`, it fails and prints the repair for that tag:
   `gh release edit preview-<N> --draft`, which hides it. In every other case it fails,
   says what is wrong, prints no command, and points to `releasing.md` §5: never edit or
   hide a `v*` release.
5. `delete` accepts only `preview-<N>`, and only a release that GitHub reports as a draft or
   a pre-release. It runs `check` before and after.

`draft`, `publish` and `delete` need a terminal, because the admin account can be in the
keyring of a computer where agents work; `publish` and `delete` also need the typed tag.

What is left: someone who later unticks "pre-release" on the web page. Macs then say
"Couldn't check right now", install nothing, and work again after the repair.

The rules are functions of `scripts/preview/lib.sh` that take JSON (`check_run`,
`check_draft`, `check_assets`, `check_latest`), so tests need no network. The notes,
`packaging/preview-notes.md`, begin with "Preview for Windows and Linux. On a Mac, use
the latest release" and its link. Then: not signed, not tested by us on a real computer,
no automatic updates, and the links.

### 3.8 Guides, checklist and bug form

All in English, with the Portuguese name beside a button that the reader must find: the
system of a tester can be in Portuguese. Since 2026-12-26 the website and
`README.md` offer the preview too ([SPEC-0036](SPEC-0036-three-systems-in-public.md)). The preview notes, `docs/README.md` and
`docs/process/releasing.md` (new section 9, the steps of §3.7) link to them.

| | `docs/install-windows.md` | `docs/install-linux.md` |
| --- | --- | --- |
| Start | "Preview", in the first paragraph. Windows 10 22H2 or 11, Intel or AMD | "Preview", in the first paragraph. x86_64, glibc 2.35 or later. Ubuntu, Mint, Debian: the `.deb`. Fedora, Arch, others: the AppImage |
| Check | `Get-FileHash .\Breathbar_<v>_x64-setup.exe`, compared with `SHA256SUMS.txt` (capital letters do not matter). If it differs, delete the file and tell us | `LC_ALL=C sha256sum -c SHA256SUMS.txt --ignore-missing`, so that the answer is `OK` in every language; the same |
| Install | Run it. No administrator password. WebView2 comes from Microsoft if it is missing | `.deb`: `sudo apt install ./Breathbar_<v>_amd64.deb`; only this asks for a password. AppImage: save it as `~/Applications/Breathbar.AppImage` and make it executable. Start it with `setsid -f <path> > /dev/null 2>&1`, so that it does not end with the terminal; if FUSE is missing, add `--appimage-extract-and-run` |
| Update | Quit Breathbar, run the new installer, choose **Do not uninstall** ("Não desinstalar"). The other choice, selected at first, works too, but turns "Start with Windows" off | `.deb`: install the new one. AppImage: both commands, `mv` to the **same name** and `chmod +x`; with another name, "Open at login" shows off and the old file still starts |
| Good to know | Breathbar sends nothing. Microsoft's WebView2, which draws the panel, sends Microsoft its own required diagnostic data | GNOME needs the AppIndicator extension for the icon; Ubuntu has it. Plain i3 and sway do not read autostart files, so "Open at login" does nothing there. If the panel is empty (some NVIDIA drivers): quit first, because a second start only shows the first one, then start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1`. "Open at login" starts it without that, so leave it off |
| Log ("Read it before you send it", then drag the file into the form) | `Breathbar.log` in `%LOCALAPPDATA%\io.github.guilhermeeng99.breathbar\logs` | `Breathbar.log` in `~/.local/share/io.github.guilhermeeng99.breathbar/logs` |
| Remove | Settings › Apps › Installed apps. "Delete the application data" ("Remover dados do programa") also removes the folder with our identifier in `%APPDATA%` and `%LOCALAPPDATA%` | Turn "Open at login" off, then `sudo apt remove breathbar` or delete the AppImage, then the folder of the log and its namesake in `~/.cache` |

The Windows guide also has a part "Windows does not know Breathbar", which says:
- "Breathbar is free and has no paid certificate." The browser may ask whether to keep
  the file. For **Windows protected your PC**: More info, then Run anyway, only if the
  file came from our page and the hash matched. It can come back with every version.
- "If **Smart App Control** is on (Windows 11), Windows blocks Breathbar, and there is
  no way to allow just one app. We do not ask you to turn it off. Tell us." No sentence
  tells anyone to turn off a protection or to add an antivirus exception.

**`docs/test-preview.md`** exists since step 1 of SPEC-0030 §3.8, with the part **For a
careful tester** that the other specs fill. This spec writes its first part, for any friend:
one box per step, 20 minutes and then a few days of use.

1. Note the system and version, the desktop, X11 or Wayland, and the preview number.
2. Check the hash and install by the guide alone. Copy each warning word for word.
3. Find the icon near the clock (on Windows, perhaps behind the arrow). Hover, click.
4. Compare memory with Task Manager or the system monitor, and free disk with File Explorer
   or Files; note both numbers. Windows counts 1 GB as 1,024 MB and Breathbar as 1,000 MB,
   so 100 GB here is 93 GB there. That is expected.
5. Quit a program that has nothing unsaved. Scan the storage and open one folder.
6. In Settings, change language and text size. Note odd words and wrong names of pages.
7. Turn on "Start with Windows" or "Open at login", sign out and in: icon, no window.
8. Windows: turn it off in Task Manager › Startup apps. Settings shows note and button.
9. In the next days, did a notification appear? With sound? Did a click open the panel?
10. Sleep for 10 minutes: no notification arrives at once after waking.
11. After an hour with the panel closed, note the memory and CPU of Breathbar.
12. Uninstall by the guide; the start list is clean. Send the bug form and the log.

**`bug_report.yml`**: `macos` becomes a required dropdown `system` (macOS, Windows,
Linux) and a required input `computer`, "System version and computer", placeholder
`macOS 15.2, MacBook Air M2 16 GB · Windows 11 24H2, 16 GB · Fedora 44, GNOME, Wayland`.
`compare` becomes "What does the system's own tool show? (Activity Monitor, Finder, Task
Manager, system monitor)". New optional `log`, with the three paths, "Read it first"
and "drag the file into this field". It has no `render`: with it the field takes no files,
and the text of a log is soon longer than GitHub allows.

Also: `SECURITY.md` (previews are not signed; check the SHA-256) and
`docs/owner-checklist.md`. No entry in `CHANGELOG.md` yet: "Unreleased" becomes the
notes of the next Mac release.

### 3.9 Alternatives considered

| Alternative | Why not |
| --- | --- |
| `tauri-plugin-autostart`, `auto-launch` | ADR-0009 refused the first; the second resets the choice made in Task Manager |
| A new `Why` for previews | One text override says the same with no shared change |
| A separate repository for previews | "Latest" could never mix, but it is a second place to keep. Choose it if the guard ever fails |
| A workflow that repairs a wrong "latest" | It needs write permission on releases, a larger risk than the one it covers |

## 4. Acceptance criteria

Automated, with the system that runs it:

- [x] AC-1 (all): the table of §3.2 holds, with spaces, `José`, another case, 260 and
      261 units, a relative `XDG_CONFIG_HOME`; what is written reads back as on.
- [x] AC-2 (all): `packaged_exe` gives a path only for Nsis, Deb, and AppImage with an
      absolute `$APPIMAGE`.
- [x] AC-3 (Windows, Linux): register, status and unregister work on a test value and in
      a temporary folder; the Windows code never writes `StartupApproved`.
- [x] AC-4 (all): after a new epoch, a Critical state seen before it needs 120 s more;
      cooldowns and `armed` flags stay.
- [x] AC-5 (all): the updater is off (`NotBundled`) for the three installed paths.
- [x] AC-6 (Frontend): off macOS the Updates page shows only the preview text, and on
      Linux the login switch never shows the button. On macOS both render as before.
- [x] AC-7 (all): the two configuration files hold §3.5 and no `plugins` key.
- [x] AC-8 (Frontend): `preview.yml` and `measure-idle.yml` have one trigger, read-only permissions, no
      `secrets`, no `environment`, a SHA on every action and image, no `gh release`,
      `git tag` or `latest.json`.
- [x] AC-9 (Linux): `lib.sh` refuses another workflow, branch or event, a failed run, a
      `v` tag, a full release, an extra or missing file, a `latest.json` in the list, a
      latest tag `preview-7`, a third platform key, and a file that was not uploaded.
      `check` prints no command when the latest tag is `vX.Y.Z`; `delete` refuses `v1.0.1`
      and a full release. After a failed upload `draft` prints the `delete` command.
- [x] AC-10 (`preview.yml`, after the merge): one green run, with every check of §3.6,
      gives `breathbar-preview` with the five files.
- [x] AC-11 (review): `release.yml`, `scripts/release/`, `scripts/install.sh`,
      `README.md` and `site/` have no diff, and SPEC-0030 §3.2 holds.
- [x] AC-16 (Frontend): the commands of the guides hold §3.8: the check answers in English,
      every start is apart from the terminal, both parts about the AppImage make it
      executable. The quoted names of buttons are those of the catalog, in both languages,
      and the form takes the log as a file.

On a real computer (step numbers are those of `docs/test-preview.md`):

- [ ] AC-12 (owner's Mac): after a preview is published, `prerelease.sh check` passes
      and "Check now" still says "You're on the latest version."
- [ ] AC-13 (friend, Windows 11): steps 2, 7, 8, 9, 10 and 12 pass.
- [ ] AC-14 (friends, GNOME and KDE): steps 2, 7, 9 and 12 pass, with each package once. The
      AppImage stays open when the terminal closes.
- [ ] AC-15 (friend): someone new to the project installs it with the guide alone.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `login_item::run_key::tests`, `login_item::autostart::tests`; also that the names equal `productName` and the identifier | yes |
| AC-2 | `login_item::tests::packaged_exe_cases` | yes |
| AC-3 | `service_windows::tests::round_trip`, `service_linux::tests::round_trip`; on every system `login_item::tests::the_windows_code_never_writes_startup_approved` (reads the source) | yes |
| AC-4 | `notify::deliver::tests::a_new_epoch_restarts_the_streaks`, `the_first_epoch_changes_nothing`; `notify::tests::sleep` | yes |
| AC-5 | `updater::env::tests::windows_and_linux_paths_are_not_bundled` | yes |
| AC-6 | `updates-group.test.tsx`, `login-item-switch.test.tsx`, with `@/lib/os` mocked | yes |
| AC-7 | `updater::config_tests::bundle_per_system` | yes |
| AC-8 | `src/lib/preview-workflow.test.ts` (reads both files as text) | yes |
| AC-9 | `scripts/test-preview.sh`, a new step of the CI job `Linux` | yes |
| AC-10 | one run of `preview.yml` | started by hand |
| AC-11 | `git diff main --` on those paths | review |
| AC-12 to AC-15 | owner checklist, `docs/test-preview.md` | no |
| AC-16 | `src/lib/preview-guides.test.ts` (reads the guides and the form as text) | yes |

The asserts with macOS texts in `notify/tests/text.rs` get `cfg(target_os = "macos")`; a new
test checks the same events with `Catalog::text(Some("windows"), …)` and `Some("linux")` on
every system.

## 6. Risks and open questions

- **Not verified:** the packages on a computer that a person uses. CI built, installed and
  started them (§7), but has no download warning, no FUSE and no desktop.
- **Some friends cannot run it at all**: Smart App Control, or a company PC. Open, for
  the owner: a paid certificate if this stops too many people.
- `StartupApproved` can change its format; the switch could then say on when it is not.
  It may also survive an uninstall, so a new install can start in "needs approval".
- The AppImage carries its own WebKitGTK, which gets fixes only with a new preview.

## 7. Verification

On 2026-12-25, on a Mac and on the Windows and Linux computers of CI.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1, AC-2, AC-5, AC-7 | Pass | the tests of §5; the CI jobs `Windows` and `Linux` repeat them |
| AC-3 | Pass | the check of the source, on all systems; in CI `login_item::service::platform::tests::{round_trip, this_build_is_not_a_package}` on both, and `live_ci::the_real_run_key` on Windows |
| AC-4 | Pass | the tests of §5; a cooldown and a runaway that had calmed down also cross a sleep in `notify::tests::sleep` |
| AC-6 | Pass | the tests of §5. For macOS also: the old and the new component side by side gave the same HTML in 12 states of the update and 5 of the switch, in two languages |
| AC-8 | Pass | `preview-workflow.test.ts`; it fails with `contents: write` |
| AC-9 | Pass | `scripts/test-preview.sh`, 157 checks, on a Mac with bash 3.2; the CI job `Linux` repeats it. Ten rules were undone in turn: checks failed every time |
| AC-10 | Pass | 2026-12-26, [first run on `main`](https://github.com/guilhermeeng99/breathbar/actions/runs/51978047823), number 3: green, every check of §3.6, five files, version 1.0.1-preview.3. Before that, one run with another trigger on a throwaway branch |
| AC-11 | Pass | the five paths have no diff with `main`. The macOS proof of SPEC-0030 §3.2 for the whole stack is in its AC-1, with the rehearsal of the release path: 15 of 15 checks |
| AC-12 to AC-15 | Open | the owner's Mac and [`docs/test-preview.md`](../test-preview.md) |
| AC-16 | Pass | `preview-guides.test.ts`; its tests fail with the guides and the form as they were. That the commands work on a real desktop is part of AC-14 |

Tests on macOS: Rust 609 before, 630 after; Frontend 1,007 before, 1,029 after,
and 6 more for AC-16.

Two tests named `live_ci` run on the CI computers. On Windows one writes a value with a name
of its own in the real `Run` key, reads it with `reg.exe` and removes it. On Linux one runs
a small notification server on the session bus and looks at what the desktop gets from a
notification of ours: sender, icon, no sound, and a click that comes back.

## 8. Implementation log

**2026-12-25.** The foundation (SPEC-0030 step 3) already had §3.1, the texts of §3.4 and
the files of §3.5. Built here: §3.2, the pages of §3.3, the tests, the workflows, the
scripts and the documents.

- **Reading the source of Tauri CLI 2.13.1** settled some details. The silent uninstaller
  returns before it is done, so `smoke-windows.ps1` waits for the result. The installer puts
  our identifier on the shortcut, which notifications need, so the script checks that too.
- **An AppImage without FUSE** starts only with `--appimage-extract-and-run`. The runtime
  takes that word away before our program sees it, so "Open at login" cannot repeat it and
  such a login starts nothing. The guide says so.
- **`gh run view` does not say which file a run comes from**, and a name can be copied. So
  `draft` asks the REST API, which gives the path of the workflow.
- **A draft has no git tag yet.** `delete` removes the tag only where there is one.
- **A review of the guides** found commands that fail for a real reader. `sha256sum`
  translates `OK` ("SUCESSO"). The log is also written to the terminal, and the log library
  panics when it can write neither there nor to the error output. So a start needs both
  `setsid`, against the end of the terminal, and `/dev/null`.

**Not verified:** what a person meets when they download and open the packages.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-25 | §3.2: the switch has no button on Linux for "needs approval" either | AC-6 says never; the state cannot happen there, so one rule is enough |
| 2026-12-25 | §3.2, §3.6: a log line names the package, and the two checks wait for it | Without it a green run would not show that "open at login" is available in a package |
| 2026-12-25 | §5: the tests of AC-3 and AC-4 have other places | The check of the Windows source runs on every system, and the epoch belongs to `Notifier` |
| 2026-12-25 | §3.7, AC-9: a draft must have every file `uploaded` and larger than 0; `draft` prints the `delete` command when it fails | `gh` keeps the draft after a failed upload, and only the names were compared |
| 2026-12-25 | §3.8, AC-16: the check answers in English; Portuguese names beside the buttons | coreutils says "SUCESSO" on a system in Portuguese, and the guide then said to delete a good file |
| 2026-12-25 | §3.8, AC-16: the AppImage starts apart from the terminal; the update has both commands | It ended with the terminal, and a new file is not executable |
| 2026-12-25 | §3.8, AC-16: for an empty panel, quit first, and leave "Open at login" off | A second start hands over to the first one, which does not have the variable |
| 2026-12-25 | §3.8, AC-16: the log is a file in the bug form, not text | `render` allows no file, and a log is longer than GitHub's limit for a text |
| 2026-12-26 | §3.8: the sentence "`README.md` and `site/` do not change until a public release, not a pre-release, has the files" is gone | The owner wants the preview on both; SPEC-0036 says how |
| 2026-12-26 | §3.7: the notes send people to the website for the next preview, no longer to "this page" | The page of a preview is deleted when a newer one is out |
