# SPEC-0030: Windows and Linux, foundation

| Field | Value |
| --- | --- |
| Status | Done |
| Milestone | M7 |
| Requirements | FR-67, FR-68, NFR-7, NFR-8, NFR-12 |
| Related ADRs | ADR-0012, ADR-0008, ADR-0005, ADR-0011 |
| Branch / PR | steps 1 to 8 of §3.8: [69](https://github.com/guilhermeeng99/breathbar/pull/69), [70](https://github.com/guilhermeeng99/breathbar/pull/70), [71](https://github.com/guilhermeeng99/breathbar/pull/71), [73](https://github.com/guilhermeeng99/breathbar/pull/73), [74](https://github.com/guilhermeeng99/breathbar/pull/74), [75](https://github.com/guilhermeeng99/breathbar/pull/75), [76](https://github.com/guilhermeeng99/breathbar/pull/76), [72](https://github.com/guilhermeeng99/breathbar/pull/72) |
| Created / Done | 2026-12-25 / 2026-12-25 |

## 1. Summary

Breathbar runs on Windows and Linux from the same repository, with the same panel,
the same three levels and the same plain sentences. This spec sets the rules all the
other port specs follow: how macOS is protected, where code for each system goes, how
the texts change per system, how the three systems are checked, and in which order the
work lands.

## 2. Scope

**In scope**
- The protection of macOS and its proof (§3.2).
- The file layout, the shared contract changes and the decisions between areas.
- Texts per system in the two locale files.
- Configuration files per system, the Windows icon, `.gitattributes`.
- Two CI jobs, and a script that type-checks the two other systems from a Mac.

**Out of scope** (each has its spec)
- [SPEC-0031](SPEC-0031-windows-linux-metrics.md): metrics and health levels.
- [SPEC-0032](SPEC-0032-windows-linux-processes-and-quit.md): processes, app icons, quit.
- [SPEC-0033](SPEC-0033-windows-linux-tray-and-panel.md): tray, panel, Settings window.
- [SPEC-0034](SPEC-0034-windows-linux-storage.md): storage scan and system links.
- [SPEC-0035](SPEC-0035-windows-linux-packages.md): notifications, launch at login,
  preview packages, install guides.
- The updater and a joint release on Windows and Linux: a later spec, after real people
  have used the previews. Until then `updater/env.rs` answers `Unavailable`, as it
  already does for anything that is not a `.app`.
- ARM64, `.rpm`, Flatpak, Snap, MSI, and any change of behaviour on macOS.

## 3. Design

### 3.1 The same product

A person who knows Breathbar on a Mac must recognise it: icon near the clock, calm when
all is well, one sentence when not, the panel with Memory, Processor and Storage. What
the system cannot do is left out, not imitated:

| Feature | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Icon, tooltip, click opens the panel | yes | yes | yes where the desktop reports the click; else through the icon's menu |
| Text beside the icon (modes B, C, D) | yes | no | no |
| Memory, CPU, storage levels | yes | yes, own numbers | yes, own numbers |
| Heat | yes | no | no |
| Low power mode line | yes | yes | where the firmware reports it |
| "In the background" CPU rule | yes | yes | X11 only |
| Quit and force quit | yes | yes, own words | yes, own words |
| Storage scan | yes | yes, own places | yes, own places |
| Full Disk Access flow | yes | does not exist | does not exist |
| Notifications, launch at login | yes | yes | yes |
| In-app updates | yes | not yet | not yet |

### 3.2 macOS is protected

"macOS does not change" is a rule with a proof. In every port pull request:

- (a) the checks **Frontend**, **Rust** and **App build** are green, and no existing test
  is removed or made weaker. A test may move, or get a `cfg` when it cannot compile on
  another system or asserts a macOS text or number; then a sibling test covers the other
  systems. The number of tests that run on macOS never goes down;
- (b) `cargo tree --locked --target aarch64-apple-darwin -e normal,build` (features
  included, `-f "{p} {f}"`) is identical to `main`;
- (c) `tauri.conf.json`, `Info.plist`, `capabilities/`, `src-tauri/macos/`, `build.rs`,
  `rust-toolchain.toml`, `package.json`, `bun.lock`, `vite.config.ts`, the existing files
  in `icons/`, and in `Cargo.toml` everything but the Windows and Linux blocks have no
  diff. A spec names any exception;
- (d) in files that macOS compiles, the diff holds only moves, `cfg` attributes and the
  shared changes that a spec lists by name (§3.4);
- (e) every text that macOS shows is the same. A test proves that macOS ignores the
  overrides, and a comparison with `main` proves that no base text was removed or changed.
  For each language file, this prints nothing:

  ```bash
  q='del(.windows,.linux) | paths(scalars) as $p | "\($p|join("."))=\(getpath($p)|tojson)"'
  comm -23 <(git show origin/main:locales/en.json | jq -r "$q" | sort) <(jq -r "$q" locales/en.json | sort)
  ```
- (f) when Rust code that macOS compiles changes outside tests, these run on a Mac before
  and after: `cargo test --locked` and `cargo test --locked -- --ignored quit::live`; for
  the sampler also `scripts/check-sampler.sh`; for the scan or privacy also one scan of the
  debug app without Full Disk Access: no permission prompt, the same places, and counts
  that differ only by what changed on the disk meanwhile;
- (g) when `src/` or CSS changes, the panel with the fixtures of `src/test/fixtures` and the
  Settings window look the same on a Mac, light and dark, before and after. A new CSS rule
  is below `html[data-os]`, `html[data-panel]` or `@media (forced-colors: active)`;
- (h) after steps 3 and 8 the release path is rehearsed without secrets with
  `scripts/release/dry-run-local.sh`;
- (i) `CHANGELOG.md` gets no entry before a joint release: its "Unreleased" part becomes the
  notes of the next Mac release. The devlog and the preview notes tell what changed.

The release workflow, the names of the macOS files and `latest.json` are not touched by
SPEC-0030 to SPEC-0035.

### 3.3 Where the code goes

- Siblings: `<name>.rs` is the macOS file and stays; `<name>_windows.rs` and
  `<name>_linux.rs` export the same functions. The parent module chooses:

  ```rust
  #[cfg_attr(target_os = "windows", path = "memory_windows.rs")]
  #[cfg_attr(target_os = "linux", path = "memory_linux.rs")]
  mod memory;
  ```
- Rules and parsers of a system are **pure** and compiled for tests on every system, so
  `cargo test` on a Mac covers them. Only the thin calls are behind `cfg`.
- Numbers live in `health::thresholds` and in the
  [health model](../product/health-model.md), also when they belong to one system.
- A macOS-only module (`dock`, `panel`, `privacy::fda`...) gets a sibling with the same
  functions, or its callers get a `cfg`; the smaller diff wins.
- `#[cfg_attr(not(target_os = "macos"), allow(dead_code))]` is allowed on pure code whose
  tests should run everywhere, never on a whole module of ours.
- Every `unsafe` block has a `SAFETY` comment. Files stay under about 400 lines.

### 3.4 Shared contract changes

macOS always gives the value in the third column, and a test says so. A port spec may add
a row in its own table of shared files; that row counts as listed here.

| Change | Why | On macOS |
| --- | --- | --- |
| `Sample.front_known: bool` | On Wayland the app in front is unknown. An empty list would make the rule "in the background" accuse the app in use | `true` |
| `CauseId` gets `SearchIndex`, `Antivirus`, `SystemUpdate`, `Maintenance`, `CloudSync`, `Backup` | Other systems have other temporary causes | never produced |
| `AppRowDto.quitNote` (optional): `"mayLose"`, `"endsNow"` | On Linux and Windows some programs cannot ask about unsaved work, and the confirmation must say it | absent from the JSON |
| Notification streaks are cleared after a sleep | On Windows `Instant` counts sleep | not compiled in |
| `CategoryId` gets `systemUpdates`, `wsl`, `sandboxedApps`, `systemLogs`; three part ids | Other systems keep other large things | never produced |
| `AccessDto.links` (optional) | On Linux a system tool may not be installed, and its button must not show | absent from the JSON |
| `panel:will-show` may carry `noTray: true` | On a Linux desktop without a tray the panel is a normal window and says why | never sent |
| `quit_app` may get `seq`, the snapshot that was on screen | On Windows ending a program cannot be undone, so the click must act on what was shown (SPEC-0032 §3.9) | not sent |
| `updates-group.tsx`, `login-item-switch.tsx`, `quit-controls.tsx`, the footer, `menu-bar-page.tsx` ask for the system | No updater, page or text there | the same markup |

Code that moves so that the other systems can use it, with the same behaviour and the same
tests on macOS (step 2 of §3.8):

| Move | Spec |
| --- | --- |
| `HideReason` and `PanelState` out of `panel.rs`; `PanelState` becomes generic over the placement type | SPEC-0033 §3.1 |
| The AppKit calls of `tray/mod.rs` into `tray/native.rs` | SPEC-0033 §3.1 |
| The totals loop of `processes::group` into `aggregate()`; the neutral part of `quit/os.rs` into `quit/os_types.rs` | SPEC-0032 §3.1 |
| The CPU maths, `SystemRead` and `FrontTracker` of the sampler; its own column constants, compared with those of `libc` by a macOS test | SPEC-0031 §3.1 |
| `Entry` and `Kind` of the scan, and the small functions around the gate and the roots | SPEC-0034 §3.2 |

`bundle_id` and `bundle_path` keep their names. On the other systems they hold the app's
stable id and the file its icon comes from (SPEC-0032).

### 3.5 Texts per system

- `locales/en.json` and `locales/pt-BR.json` get two optional top-level objects,
  `windows` and `linux`, with the same key paths as the base. On Windows the lookup is
  `windows.<key>`, then `<key>`; on Linux `linux.<key>`, then `<key>`; on macOS only
  `<key>`. No base text changes.
- Rust chooses by `cfg`. React chooses at build time from `TAURI_ENV_PLATFORM` in
  `src/lib/os.ts`; anything unknown means macOS, so the website, the tests and the browser
  preview do not change. Outside macOS the page gets `<html data-os="…">` for CSS.
- **System language.** `i18n::system_languages() -> Vec<String>` keeps its signature and its
  macOS body gets a `cfg`. Windows (`i18n/languages_windows.rs`):
  `GetUserPreferredUILanguages(MUI_LANGUAGE_NAME)` (feature `Win32_Globalization`), once for
  the size and once for the list; a failure is logged and gives an empty list, so English.
  Linux (`i18n/languages_linux.rs`): the pure `languages_from_env(get: impl Fn(&str) ->
  Option<String>) -> Vec<String>`. The locale is the first non-empty of `LC_ALL`,
  `LC_MESSAGES`, `LANG`. If it is `C` or `POSIX`, also with an encoding (`C.UTF-8`), the
  list is empty; else the entries of `LANGUAGE` (split at `:`) come first, then the locale.
  Each entry is cut at `.` and `@`, and `_` becomes `-`. SPEC-0032 uses it for the names in
  desktop files.
- Words: Windows says "PC", Linux says "computer" / "computador". Windows says Close /
  Fechar and End task / Finalizar tarefa, as Task Manager does. Linux says Quit / Sair and
  Force quit / Forçar saída.
- Tests: an override exists in the base, in both languages, with the same placeholders; no
  text resolved for Windows or Linux names a Mac thing (Mac, macOS, Finder, Activity
  Monitor, menu bar, Dock, Full Disk Access...), except keys on a list of texts never
  shown there; the "no technical words" test covers the overrides too.

### 3.6 Configuration

- `tauri.conf.json` stays byte-identical. `tauri.windows.conf.json` and
  `tauri.linux.conf.json` are merged over it by Tauri only on their system. A merge replaces
  arrays whole, so both repeat `app.windows`; a test compares the repeated fields with the
  base file and allows only the listed differences.
- `icons/icon.ico` is made from `icons/icon.png`. Windows builds fail without it.
- `.gitattributes`: text files are LF on every system, images and icons are binary.
- `Cargo.toml` gets one dependency block for Windows and one for Linux.
- Local data: settings stay in the app data folder. The disk history, the notification
  ledger and the scan cache describe one computer, so on Windows they go to the local, not
  the roaming, folder. One function answers for all three:
  `local_state_dir(&AppHandle) -> tauri::Result<PathBuf>` in `lib.rs`,
  `app_local_data_dir()` on Windows and `app_data_dir()` elsewhere. `first-run-done` of
  SPEC-0033 uses it too; `settings_path` keeps `app_data_dir()`.

### 3.7 Checks

- **CI:** two new jobs in `ci.yml`, `Windows` (`windows-2025`) and `Linux` (`ubuntu-24.04`):
  clippy with `-D warnings` on all targets, `cargo test`, a debug build of the app without a
  package, and a start of that build: it must still run after 20 s, or the job prints its
  log and fails. The Linux job installs `xvfb` and runs the tests and the start under
  `xvfb-run -a`, because GTK does not start without a display. The three existing jobs do
  not change. The ruleset does not change, so the new jobs report and do not block.
- **Live tests on those computers:** a test that needs the real system (its process list, its
  memory, ending a program it started) is `#[ignore]`d and lives in a module named `live_ci`.
  Both jobs run them after the other tests, one at a time, and print what they read. The
  start check also saves a picture of the screen as a workflow artifact, so that the look can
  be seen without such a computer. Neither is a desktop that a person uses.
- **From a Mac:** `scripts/check-other-systems.sh` runs clippy for both systems with the
  real crates and stand-ins for the C compiler, `pkg-config` and the resource compiler. It
  checks types and lints; it builds and runs nothing. It needs the two Rust targets
  (`rustup target add`), and says so when they are missing.
- **What no check covers:** how it looks and feels on a real desktop. Those checks are in
  [`docs/test-preview.md`](../test-preview.md): a short list for any friend, and a second
  part, **For a careful tester**, with one box for each real-computer criterion of the port
  specs, ending with its number (`0032 AC-15`). Each pull request writes its own boxes. The
  [owner checklist](../owner-checklist.md) links to it and lists only the owner's steps.

### 3.8 Order of the pull requests

Each one is green on macOS alone and is based on the one before.

| # | Pull request | macOS sees |
| --- | --- | --- |
| 1 | This documentation | nothing |
| 2 | Neutral cuts: `.gitattributes` and the moves of §3.4 | moves only |
| 3 | Foundation: `cfg` choices, stubs, configuration, texts, CI jobs | `cfg` only |
| 4 | SPEC-0031 metrics and levels | the `front_known` field, always true |
| 5 | SPEC-0032 processes, icons, quit | `cfg`; `quitNote` and `seq`, both absent |
| 6 | SPEC-0033 tray, panel, Settings | the same calls in the same order |
| 7 | SPEC-0034 storage | the edits of its §3.2, with equal results; four ids it never uses |
| 8 | SPEC-0035 notifications, login, packages, guides | one function moved in `notify/deliver.rs`, `cfg` in `login_item/`; the same calls |

A stub answers "unknown" or "not supported" and never invents a value.

**Writing 4 to 7 at the same time.** They may be written in parallel once step 3 exists, and
they land in the order of the table, each rebased on the one before. For that, step 3 also
holds what several of them share: every direct crate of the port with the union of the
`windows` features; every new base key and every override; the `mod` lines with stubs in
`lib.rs`; `store_app_pid(hwnd) -> Option<u32>` in `top_windows.rs`; and
`awake_time() -> Duration`, a clock that does not count sleep, in
`sampler/system_windows.rs`. The files they still share are `src/lib/ipc.ts`, `lib.rs`,
`panel_dto/storage.rs` and the documents: add lines, do not reorder them.

**Documents, with the code they describe.** 3: `architecture/overview.md`. 4:
`health-model.md`, `metrics-collection.md`. 5: `metrics-collection.md`, FR-30 to FR-32. 6:
`ux-spec.md`, FR-1, FR-3, FR-10, FR-66. 7: `storage-scanning.md`, FR-18, FR-33, FR-40,
FR-42. 8: the guides, FR-60, FR-65. A changed requirement gets one sentence that starts with
"On Windows and Linux"; the sentence about the Mac stays.

## 4. Acceptance criteria

- [x] AC-1: On macOS, each port pull request passes §3.2 (a) to (i); its text says so with
      the numbers of tests before and after.
- [x] AC-2: `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`
      pass on Windows and on Linux in CI.
- [x] AC-3: A debug build of the app succeeds on Windows and on Linux in CI.
- [x] AC-4: On macOS every key of both locales resolves to its base text; `Sample.front_known`
      is always true; no new `CauseId` can be produced; `quitNote` never appears in the JSON;
      and the comparison of §3.2 (e) is empty.
- [x] AC-5: Overrides follow the rules of §3.5.
- [x] AC-6: The repeated `app.windows` entries differ from the base file only in the listed
      fields.
- [x] AC-7: The required checks in `.github/rulesets/main.json` and the release workflow have
      no diff.
- [x] AC-8: `scripts/check-other-systems.sh` fails when a Windows or Linux file has a type
      error, and passes on a clean tree.
- [x] AC-9: `pt_BR.UTF-8`, `pt_BR@euro` and `LANGUAGE=pt_BR:en` give Portuguese; `C`,
      `C.UTF-8`, `POSIX`, nothing and `en_US.UTF-8` give English. On the Windows runner the
      real call gives a list that is not empty.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | CI, `cargo tree` and `git diff` compared with `main`, in the pull request text | partly |
| AC-2, AC-3 | CI jobs `Windows` and `Linux` | yes |
| AC-4, AC-5 | Rust and Vitest tests | yes |
| AC-6 | `config_tests` | yes |
| AC-7 | `git diff main -- .github/rulesets .github/workflows/release.yml` | review |
| AC-8 | run once with an error put in on purpose | no |
| AC-9 | `i18n::languages_linux::tests` on every system; `i18n::languages_windows::tests` | yes |

## 6. Risks and open questions

- Everything about Windows and Linux desktops comes from documentation and library source.
  The previews are the first real test. The levels in SPEC-0031 may need new numbers.
- Memory with the panel closed (NFR-1, 150 MB) was not measured with WebView2 or WebKitGTK
  and may be missed. SPEC-0033 has the measurement.
- New CI caches share 10 GB with the macOS caches. If the macOS jobs get slower, the new
  jobs stop saving a cache.
- The number of pull requests is high for one owner to read. Each one says in its first
  lines what the Mac sees.

## 7. Verification

After step 8 (2026-12-25). Windows and Linux are the CI computers, not desktops of people.

| AC | Result |
| --- | --- |
| AC-1 | Pass. The numbers of each step are in its pull request. For the whole stack: 592 → 914 Rust and 986 → 1,090 page tests, none of `main` is gone; `cargo tree` identical; no protected file and no base text changed; `quit::live` 3 of 3; `check-sampler.sh` 15 of 15; `dry-run-local.sh` 15 of 15. The code of `main` and of the stack were run side by side with the same made-up computers: 180,000 samples and 269,847 quit requests, 0 differences. The panel and Settings gave the same page in 44,150 states, and the same picture in 3,328 states in WebKit. The debug apps of both gave the same log lines, scan result and windows. Not tried: a real quit by hand in the new app, other versions of macOS |
| AC-2 | [One run](https://github.com/guilhermeeng99/breathbar/actions/runs/51800795598) of the whole stack: Windows 825 tests and 34 live tests, Linux 813 and 41, clippy clean on both |
| AC-3 | Both builds pass, and the app was still running after 20 s. On Linux the picture shows the panel |
| AC-4, AC-5, AC-6 | `i18n`, `config_tests`, `locales.test.ts`; `front_known` and `quitNote` are set in one place each |
| AC-7 | No diff |
| AC-8 | A type error put into a file of each system made the script fail; it passes on the clean tree |
| AC-9 | `languages_linux::tests`, `languages_windows::tests`; the Windows computer answered `en-US` |

## 8. Implementation log

### Step 1 (2026-12-25)

Three independent reviews of the port specs gave 48 findings: all right, all applied. A
fourth reader compared each one with the corrected text and read the six specs again: 13
more findings, most of them side effects of the corrections, all applied. Then the specs
were approved in autonomous mode.

### Step 2, the neutral cuts (2026-12-25)

What moved, so that a test or a search finds it again. No function changed what it does.

| Before | Now |
| --- | --- |
| `sampler/cpu.rs` `total_pct` and its tests | `sampler/maths.rs` |
| `sampler/frontmost.rs` `FrontTracker` | `sampler/front_tracker.rs` |
| `processes/group.rs` `RawProc` and the sums | `processes/aggregate.rs` |
| `panel.rs` `PanelState`, tests `panel::tests` | `panel_state.rs`, `panel_state::tests` |
| tray's `set_accessibility_label` | `tray::native::set_label` |

### Step 3, the foundation (2026-12-25)

Every place that SPEC-0031 to 0035 fill exists as a stub that answers "unknown", "not
supported" or an empty list. The app starts on both systems and says "Reading your computer's
data…". An independent review found no difference on macOS and five gaps, all closed: the
live checks of §3.2 (f) and (h) had not been run; CI never started the app; a scan could have
started on Windows without the rule for cloud files; one Windows feature was missing in
`Cargo.toml`; a comment about the tray was wrong.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-25 | §3.7: tests named `live_ci`, and a picture of the screen | The CI computers are the only real Windows and Linux computers the project has |
