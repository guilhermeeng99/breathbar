# SPEC-0019: Full Disk Access flow and "places I can't see"

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending) |
| Milestone | M5 |
| Requirements | FR-42 (all of it); supports FR-40 (Downloads opt-in, the prompt-safe gate the scanner uses), FR-17, NFR-9 (Full Disk Access survives an update), NFR-4, NFR-10 |
| Related ADRs | [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0002](../architecture/decisions/0002-distribution-outside-app-store.md) |
| Depends on | SPEC-0024 (signed builds; `scripts/sign-local.sh`, `check-signature.sh`), SPEC-0018 (scanner: calls `privacy::gate` before every syscall, reports one `BlockedPlace` per catalog unit, offers a rescan request; because it merges first, its PR writes this spec's `privacy/gate.rs`, `privacy/fda.rs` and minimal `AccessState` to the text of §3.3–§3.4), SPEC-0012 (`system_links.rs`, `SettingsPane`, `OpenError`, `HideReason::Handoff`, `StorageDto`, `storage-section.tsx`), SPEC-0009 (snapshot envelope, `seq`, publish path, primitives), SPEC-0013 (settings file, `SettingsPatch`, `apply::set` chain, `settings:changed`, Settings window, `height_for`), SPEC-0015/0016/0017 (canonical field order, hand-written `Settings::default()`, full `to_json(default)` golden, fieldset order), SPEC-0022 (exit rule for `RESTART_EXIT_CODE`; shares the settings field order and fieldset order, §3.7), SPEC-0002 (`panel::show`). **Merge order:** SPEC-0018 → this spec → SPEC-0020 (which moves the row of §3.6 into its category slot). **Soft order with SPEC-0022** (M6): either may merge first; the second pins the full `to_json(default)` golden and retunes `height_for` (§3.7). **This spec owns the FDA/blocked-places contract** that SPEC-0020 consumes (§3.6, §3.10) |
| Branch / PR | `spec/0019-full-disk-access` / #30 |
| Created / Done | 2026-12-20 / — (implemented 2026-12-20; owner checks pending) |

## 1. Summary

Some heavy places (Trash, Mail, Messages attachments, iPhone backups, Docker's
disk image inside its container) are hidden by macOS privacy (TCC) unless the
user gives Breathbar **Full Disk Access** (FDA). This spec makes that visible
and optional: Rust detects FDA with one silent probe, `privacy::fda::probe`
(user-space paths only, nothing read), the scanner asks one pure `gate` function before touching
any path so it never causes a privacy prompt, and the storage section shows
one collapsed row, "Lugares que não consigo ver (3)" (UX §3.4), which opens a
short guide and a button to System Settings › Privacy & Security › Full Disk
Access. Nothing asks for permission on its own: no prompt, no notification, no
onboarding step. The one prompt Breathbar can ever cause, for the Downloads
folder, appears only right after the user turns the Downloads option on. Last,
the spec holds the owner check that an FDA grant survives an update signed
with the SPEC-0024 certificate (M5 and M6 exit criteria).

## 2. Scope

**In scope**
- `privacy` module: `FdaState`, the `gate` path policy, errno classification
  at catalog roots, `BlockedPlace`, `access_context`, access state in
  `AppState` (§3.2–§3.4).
- `privacy::fda::probe` (`privacy/fda.rs`): three values, an injectable opener
  (§3.4); the only FDA probe in the code base.
- Re-probe on launch, on panel show (background) and before each scan
  (synchronous on the scanner thread); rescan when FDA changes;
  `BREATHBAR_FAKE_FDA` debug override: the UI follows it, the scanner's
  context can only narrow (§3.4).
- `SettingsPane::FullDiskAccess` and `SettingsPane::FilesAndFolders` (§3.5).
- Downloads opt-in: `Settings.scan_downloads`, `allow_downloads` command, the
  apply-chain hook, the Info.plist purpose string, a Settings window fieldset
  (§3.7).
- `node_modules` opt-in (FR-40, "opt-in" per `storage-scanning.md`):
  `Settings.scan_node_modules`, its checkbox in the same fieldset, a rescan on
  enable (§3.7). SPEC-0018's `ScanOptions.node_modules` reads it.
- `relaunch_breathbar` command (FDA applies only after a relaunch, §3.1-5).
- `StorageDto.access: AccessDto`, the exported `AccessRow` component and its
  guide, strings (§3.6, §3.8); the contract SPEC-0020 must use (§3.10).
- Owner check: FDA survives an update with the same certificate (§3.9).

**Out of scope**
- Which categories exist and how they are sized (SPEC-0018); category rows and
  "Mostrar no Finder" (SPEC-0020).
- Desktop, Documents, iCloud Drive, Photos, Contacts, Calendars, other volumes:
  never opened in v1, not offered, not listed (§3.3). A later spec may add
  opt-ins like Downloads.
- Changing TCC from code (`tccutil`, TCC.db reads or writes, MDM profiles):
  never. Breathbar never opens any TCC database, not even as a probe.
- Cleanups (FR-34, P2).

## 3. Design

### 3.1 Facts this design rests on (verified 2026-12-20, macOS 27.0.1)

1. **FDA has no consent prompt.** In
   `/System/Library/ExtensionKit/Extensions/SecurityPrivacyExtension.appex/Contents/Resources/TCCServiceList.plist`,
   `kTCCServiceSystemPolicyAllFiles` is marked `requiresAdmin` and
   `supportsAddDeleteAction`: the user adds apps there; apps cannot ask.
2. **The probe paths fail silently.** A scratch C program (not sandboxed,
   responsible process without FDA) called `open(O_RDONLY|O_NONBLOCK|O_CLOEXEC|O_NOFOLLOW)`
   and `opendir` on `~/Library/Safari`, `~/Library/Mail`, `~/.Trash`,
   `~/Library/Messages`, `~/Library/Cookies` (and, in that one experiment,
   the system `TCC.db`): every one returned `EPERM`; `lstat` succeeded on all.
   `log show --predicate 'subsystem == "com.apple.TCC"'` for that window had no
   request attributed to the program and no `preflight=no` request at all
   (a prompt is a non-preflight `AUTHREQ`). A missing path gives `ENOENT`.
   The probe uses only user-space FDA paths (§3.4): opening the system
   `TCC.db` is a common EDR/MDM "privacy bypass" signal, and with SIP off its
   datavault protection is gone, so it could report a false `Granted`. The
   positive case (FDA granted) cannot be checked without changing TCC: owner
   check AC-15.
3. **Deep link.** The extension's `Info.plist` has
   `CFBundleIdentifier = com.apple.settings.PrivacySecurity.extension`,
   `legacyBundleIdentifier = com.apple.preference.security` and
   `allowsXAppleSystemPreferencesURLScheme = true`. `TCCServiceList.plist`
   names `Privacy_AllFiles` as a `revealElementKeyName`, so
   `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`
   still resolves on 27. **Weaker evidence for Files and Folders:**
   `Privacy_FilesAndFolders` is *not* a `revealElementKeyName`; it appears only
   in `*.lproj/PrivacySecurity.searchTerms`. That anchor may be ignored, in
   which case the URL opens Privacy & Security at its top; the UI therefore
   always names the path in words too (§3.8). We use the **legacy id** because
   the same string works on macOS 13–27 (NFR-8 floor is 14); opening it on
   screen is AC-14 (owner, or the agent on a Mac it may drive).
4. **Pane names** (`Localizable.loctable` of that extension): en "Full Disk
   Access", pt-BR "Acesso Total ao Disco". The empty-list text says apps "that
   have requested access … will appear here". **Unverified:** whether the
   silent probe of §3.4 alone adds Breathbar to that list (switched off). The
   §3.1-2 log shows no request attributed to the probing program, which
   suggests it does not. AC-13 checks it read-only (before/after); the guide
   covers both cases ("if it isn't there, click +").
5. **A grant applies only after the app quits.** Same table:
   `ALL_FILES_QUIT_ALLOW_TITLE` = "“%@” will not have full disk access until it
   is quit." (pt-BR "não terá acesso total ao disco até que seja encerrado").
   Revoking also waits for a quit. Hence `relaunch_breathbar`.
6. **Relaunch.** tauri 2.13.1 `AppHandle::request_restart` (`src/app.rs:744`)
   calls `request_exit(RESTART_EXIT_CODE)`, which a `RunEvent::ExitRequested`
   handler could cancel with `prevent_exit`; when not cancelled it ends in
   `process::restart_macos_app` (`src/process.rs`), which runs
   `/usr/bin/open -n -g <bundle>` and exits: the new instance starts in the
   background with the same bundle, so the same signature and TCC identity.
7. **TCC keys grants to the designated requirement.** With the SPEC-0024
   identity the DR is `identifier "io.github.guilhermeeng99.breathbar" and
   certificate root = H"<sha1>"`, the same for every build; ad-hoc builds use
   the cdhash and lose the grant (ADR-0011). Under `bun tauri dev` the
   responsible process is the terminal, so FDA reflects the terminal's grant:
   test with bundles only.
8. **Bundle files.** `tauri-utils` 2.11.1 `MacConfig.files` copies files
   relative to `Contents/` (used for `InfoPlist.strings`, §3.7).

### 3.2 Files

| File | Content | Size |
| --- | --- | --- |
| `src-tauri/src/privacy.rs` | types, `AccessState`, `refresh`, `access_context`, `on_downloads_enabled`, `note_settings_opened`, commands | ~200 |
| `src-tauri/src/privacy/gate.rs` | `gate`, `classify_root_errno` (pure) | ~120 |
| `src-tauri/src/privacy/fda.rs` | `Opener`, real opener, `pub fn probe(home: &Path, opener: &dyn Opener) -> FdaState` (§3.4) | ~60 |
| `src-tauri/src/privacy/tests.rs` | AC-1…AC-5, AC-10, AC-19, AC-21 | ~300 |
| `src-tauri/src/storage_scan/*` (SPEC-0018) | scanner builds `AccessContext` with `access_context` from `refresh(BeforeScan)`; one `BlockedPlace` per catalog unit (§3.3); `ScanOptions.node_modules` from settings (§3.7) | small |
| `src-tauri/src/system_links.rs` | + two `SettingsPane` variants and URLs | +15 |
| `src-tauri/src/panel_dto/storage.rs` | + `access: AccessDto` and its builder | +60 |
| `src-tauri/src/settings/*` | + `scan_downloads`, `scan_node_modules` (fields after `onboarded`, patch, hand-written defaults `false`, golden per §3.7) | small |
| `src-tauri/src/settings/apply.rs` | step 8a hooks (§3.7) | +8 |
| `src-tauri/src/settings_window.rs` (SPEC-0013 `height_for`) | retuned heights for all three text sizes | small |
| `src-tauri/src/{state,panel,lib,commands}.rs`, `build.rs`, `capabilities/main.json` | state field, show hook, setup probe, debug override, two commands, ACL | small |
| `src-tauri/Info.plist`, `src-tauri/macos/{en,pt-BR}.lproj/InfoPlist.strings`, `tauri.conf.json` | purpose string, `bundle.macOS.files` | small |
| `src/lib/ipc.ts`, `src/lib/access.ts` (+ test) | DTO types, wrappers; pure row model | ~110 |
| `src/app/sections/storage/access-row.tsx` (+ test) | exported `AccessRow({ access })`: row, guide, list | ~170 |
| `src/settings-window/settings-app.tsx`, `storage-fieldset.tsx` (+ test) | "Armazenamento" fieldset, two checkboxes | +55 |
| `src/styles/storage.css`, `src/test/fixtures/*.json` | row rules; `access` in fixtures | small |
| `locales/pt-BR.json`, `locales/en.json` | §3.8 keys | +25 each |
| `docs/product/ux-spec.md` | §4: add "Armazenamento: medir a pasta Downloads; procurar pastas node_modules" between "Abrir ao iniciar sessão" and "Sobre" | +2 |
| `docs/specs/SPEC-0013-*.md` | contract delta of §3.10 (step 8a, `height_for`) | small |

No new crate, npm package, plugin or CSP change; `libc` is already a dependency.

### 3.3 The gate: no prompt unless the user opted in

The scanner (SPEC-0018) calls `gate` before **any** syscall on a path
(`lstat`, `open`, `opendir`, `getattrlistbulk`), for category roots and for
every directory of the bounded `node_modules` walk, and then makes the syscall
on **that same path**. `gate` is pure (no I/O) and is the one place the policy
lives. It does **no normalisation**: a relative path, or any path with a `.` or
`..` component, is `Skip` (SPEC-0018 builds only clean absolute paths from
`$HOME`, resolved once with `NSHomeDirectory`). So the verdict always
describes the exact path the kernel walks.

```rust
pub enum FdaState { Granted, Denied, Unknown }     // Default: Unknown
pub enum Gate { Open, Blocked(BlockReason), Skip }   // Skip: never touched, never reported
pub enum BlockReason { FullDiskAccess, DownloadsNotAllowed, DownloadsDenied, System }
pub struct AccessContext { pub home: PathBuf, pub fda: FdaState,   // built only by access_context (§3.4)
                           pub scan_downloads: bool, pub downloads_denied: bool }
pub fn gate(path: &Path, ctx: &AccessContext) -> Gate;
/// For an open/opendir error on a catalog root (or part root) that `gate` allowed.
/// None = not a privacy error (SPEC-0018's normal error path).
pub fn classify_root_errno(errno: i32, root: &Path, ctx: &AccessContext) -> Option<BlockReason>;
```

| Path (prefix, component-wise) | Why it matters | `gate` |
| --- | --- | --- |
| relative path; any `.` or `..` component | the syscall path would differ from the checked one | `Skip` |
| `~/Desktop`, `~/Documents`, `~/Library/Mobile Documents`, `~/Library/CloudStorage`, `*.photoslibrary`, `~/Library/Application Support/AddressBook`, `~/Library/Calendars`, `/Volumes/*`, anything outside `~` not listed by SPEC-0018 | TCC folder prompts, iCloud downloads, Photos/Contacts/Calendars prompts, removable and network volume prompts | `Skip` |
| `~/Library/Caches/{com.apple.AMPLibraryAgent,com.apple.iTunes,com.apple.iTunesCloud,com.apple.itunescloudd,com.apple.Music,com.apple.podcasts,com.apple.TV,tvapp_bag}` | walking `~/Library/Caches` raised a `kTCCServiceMediaLibrary` prompt (SPEC-0018 AC-13 run, 2026-12-20; the folder is not logged, so every Apple Music/TV/iTunes cache) | `Skip` |
| `~/Downloads` | own TCC prompt | `Open` if `scan_downloads && !downloads_denied`; `Blocked(DownloadsDenied)` if denied; else `Blocked(DownloadsNotAllowed)` |
| `~/Library/Containers/*`, `~/Library/Group Containers/*` | other apps' data: may prompt "access data from other apps" (macOS 14+, group containers 15+) | `Open` only if `fda == Granted`; else `Blocked(FullDiskAccess)` **without touching** |
| FDA-only places (`~/.Trash`, `~/Library/Mail`, `~/Library/Messages`, `~/Library/Application Support/MobileSync`, `~/Library/Safari`) | TCC-protected; fail with a silent `EPERM` (§3.1-2), but nothing gains from touching them | `Open` only if `fda == Granted`; else `Blocked(FullDiskAccess)` **without touching** |
| everything else SPEC-0018 lists | no TCC | `Open` |

- **No TCC-protected path is touched without FDA.** Decided in the cross-spec
  pass: the scanner and reveal never rely on a silent `EPERM`; without FDA
  (`Denied` or `Unknown`) every FDA-only place and container is blocked by
  `gate` before any syscall. The one deliberate exception is the probe
  (§3.4), which opens four of these directories (open + close, nothing read)
  and does not go through `gate`.
- **Reported unit.** One `BlockedPlace` per SPEC-0018 catalog unit, i.e. per
  `(category, part)`: a category root, or a part root for multi-part
  categories (`mailMessages` → `mailData`, `messagesAttachments`). The first
  blocked root of a unit is recorded and not descended.
  An error **below** an `open` root (e.g. an `EPERM` sub-folder of
  `~/Library/Caches`), or a directory below a root that `gate` does not
  `Open` (not touched; `Skip` is not counted), is never a `BlockedPlace`: an
  error or a `Blocked` verdict only increments that category's
  `unreadable_dirs`, which SPEC-0020 shows as `complete: false`.
  `classify_root_errno` is never called below a root.
  So the list holds at most a handful of entries, each a place the user
  recognises.
- **Blocked by `gate`** (no syscall): the unit's `BlockedPlace` carries the
  gate's reason (`FullDiskAccess`, `DownloadsNotAllowed`, `DownloadsDenied`).
- **Errno at a root** (`classify_root_errno`, only for roots `gate` opened):
  `EPERM` on one of the known FDA-gated roots (`trash`, `mailMessages` parts,
  `deviceBackups`, `docker`) → `FullDiskAccess` when `fda != Granted` (not
  reachable through the scanner, kept total), else `System` (SIP and
  similar). `EPERM` on `~/Downloads` → `DownloadsDenied` and
  `AccessState.downloads_denied = true`. `EPERM` on any other root, and
  `EACCES` anywhere → `System` (Unix owner or mode). Any other errno → `None`.
- **Containers when FDA is missing** are reported unseen even if a given
  container would not prompt (Docker Desktop is not sandboxed): the safe side
  for the M5 exit criterion. SPEC-0018 may relax this with evidence (§6).

### 3.4 Detection and access state

The probe lives in `privacy/fda.rs` (this spec is its contract owner;
SPEC-0018's PR writes it first, to this text). It is the only FDA probe:
the scanner, `refresh` and SPEC-0020's reveal all call it by this name.

```rust
// privacy/fda.rs
pub trait Opener { fn open_dir(&self, home: &Path, rel: &str) -> Result<(), i32>; } // Err(errno)
pub struct RealOpener;                                    // privacy::nofollow openat + close
pub fn probe(home: &Path, opener: &dyn Opener) -> FdaState;               // privacy::fda::probe
```

Probes, in order, all directories under the real home: `Library/Safari`,
`.Trash`, `Library/Mail`, `Library/Messages`. The real opener goes through
`privacy::nofollow` (shared with SPEC-0018's walker): it opens the home once
(`nofollow::open_home`; the home path itself may contain a symlink such as
`/var` → `/private/var`), then calls
`openat(home_fd, rel, O_RDONLY | O_DIRECTORY | O_NOFOLLOW_ANY | O_NONBLOCK | O_CLOEXEC)`
(`nofollow::DIR_FLAGS`, via `nofollow::open_dir_below`) and closes both
descriptors at once: **no byte is read**, no directory is listed. A symlink in
any component below the home (`~/Library` → elsewhere) fails with `ELOOP`,
which counts as an "other error", so the probe never opens a place outside
the home.
First success → `Granted` (later probes not called). Else any `EPERM` →
`Denied`. Else (all `ENOENT`, or only other errors such as `EACCES`) →
`Unknown`, which the gate and the UI treat like `Denied`. SPEC-0018's
`ScanReport.full_disk_access` is `AccessContext.fda == Granted` (see the
override below). No TCC database is ever opened.

```rust
#[derive(Default)]
pub struct AccessState {                    // in AppState (state.rs)
    pub fda: FdaState,                      // Default: Unknown (never Granted before a probe)
    pub checked_at: Option<Instant>,        // Default: None
    pub awaiting_grant: bool,               // FDA pane opened in this run, still not Granted
    pub downloads_denied: bool,
    pub blocked: Option<Vec<BlockedPlace>>, // None until SPEC-0018's first scan
}
pub struct BlockedPlace { pub category: CategoryId, pub part: Option<PartId>,  // SPEC-0018 ids
                          pub root: PathBuf, pub reason: BlockReason }
pub enum Trigger { Launch, PanelShown, BeforeScan }
pub fn refresh(app: &AppHandle, why: Trigger) -> FdaState;
pub fn note_settings_opened(app: &AppHandle, pane: SettingsPane);
```

- **Initial value.** `AccessState::default()` has `fda: Unknown`,
  `checked_at: None`. Nothing is persisted, so a stale `Granted` cannot
  survive a revoke-and-relaunch.
- **`refresh(BeforeScan)`** runs **synchronously on the caller's thread** (the
  scanner's background thread), stores the result, and returns the probed
  `FdaState`; the scan builds its `AccessContext` from that return value
  (through `access_context`) before
  its first `gate` call. No race with the stored value.
- **`refresh(Launch)`** (in `setup`) and **`refresh(PanelShown)`** (from
  `panel::show` after `panel:shown` is emitted) hand the probe to a spawner
  (`std::thread::spawn` in production; an injected `Spawn` trait in tests) and
  return the currently stored value at once. They never run the probe on the
  main thread. No timer, no polling while the panel is closed.
- **On change** (`fda` differs from the stored value): `info!("privacy:
  fda={new:?} (was {old:?}, {why:?})")`, clear `awaiting_grant` if `Granted`,
  ask SPEC-0018 for a rescan (`AccessChanged`; skipped when `why ==
  BeforeScan`, the scan is already starting), and publish a snapshot through
  SPEC-0009's path (new `seq`). No change → no publish. Logs never contain
  user paths; the blocked list is logged as a count.
- `note_settings_opened(FullDiskAccess)` sets `awaiting_grant = true`; it is
  called by `open_system_settings` after a successful open.
- **Every `AccessContext` comes from one function:**
  `pub fn access_context(home: &Path, real: FdaState, scan_downloads: bool,
  downloads_denied: bool, fake: Option<FakeFda>) -> AccessContext` (pure;
  `fake` is `None` in release builds). Callers: SPEC-0018's scan (with the
  value `refresh(BeforeScan)` returned), SPEC-0020's reveal (with a fresh
  `probe`) and SPEC-0020's `revealable` builder (with `AccessState.fda`).
- **Debug override** `BREATHBAR_FAKE_FDA=granted|denied|unknown`, read once in
  SPEC-0012's `#[cfg(debug_assertions)]` block in `lib.rs` into a `FakeFda`
  (it also records whether SPEC-0018's debug `BREATHBAR_SCAN_HOME` is set).
  Invalid value → ignored with `warn!`. Its two effects:
  - **UI: always follows the fake.** `AccessDto.fda` and the row model show
    the faked value.
  - **Scanner/reveal context: can only narrow.** In `access_context`,
    `denied` and `unknown` are honoured anywhere (real home included): the
    context's `fda` becomes that value, so `gate` blocks every FDA-only place
    and container **without touching it**, whatever the real TCC state.
    `granted` is honoured **only** when `BREATHBAR_SCAN_HOME` is set (a
    fixture tree); on the real home it is ignored for the context (the real
    probe value is used) with one `warn!`, so a fake grant never opens
    `~/Library/Containers/*` and cannot cause the "data from other apps"
    prompt. SPEC-0018's `ScanReport.full_disk_access` is `context.fda ==
    Granted`; with a fake set the scanner also logs the real probe as
    `probed=` (SPEC-0018 §3.8). AC-19 (UI) and AC-21 (context) pin both.

### 3.5 System Settings targets

`SettingsPane` (SPEC-0012) gains two variants; the command, its ACL and
`HideReason::Handoff` behaviour are unchanged.

| Variant (JS) | URL |
| --- | --- |
| `fullDiskAccess` | `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles` |
| `filesAndFolders` | `x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders` (anchor less certain, §3.1-3; fallback is Privacy & Security, and the text names the path) |

`relaunch_breathbar` (panel capability only): logs `info!("privacy: relaunch
requested")`, then `app.request_restart()` (§3.1-6). It is offered only while
`awaiting_grant` is true. The new instance starts with the panel closed.
**Exit rule** (SPEC-0022 §3): no `RunEvent::ExitRequested` handler may call
`prevent_exit` when `code == Some(RESTART_EXIT_CODE)`, or "Reabrir o
Breathbar" silently does nothing; AC-11 guards it.

### 3.6 Panel: `AccessDto` and `AccessRow` (the contract)

This is the one FDA/blocked-places contract. SPEC-0020 consumes it as is
(§3.10); there is no second FDA field anywhere in the snapshot.

```rust
#[serde(rename_all = "camelCase")]
pub struct AccessDto {                   // StorageDto.access
    pub fda: FdaStateDto,                // "granted" | "denied" | "unknown" (UI value, §3.4 override)
    pub awaiting_grant: bool,
    pub scanned: bool,                   // AccessState.blocked is Some (a scan in this run, or the cache)
    pub places: Vec<BlockedPlaceDto>,    // at most 20, SPEC-0018 catalog order
    pub blocked_count: u32,              // JSON "blockedCount": all blocked places
}
#[serde(rename_all = "camelCase")]
pub struct BlockedPlaceDto { pub category: String,          // SPEC-0018 CategoryId, camelCase
                             pub part: Option<String>,      // SPEC-0018 PartId, camelCase
                             pub display_path: String,      // "~/Library/Mail"; home → "~"
                             pub reason: BlockReasonDto }   // fullDiskAccess | downloadsNotAllowed | downloadsDenied | system
```

`StorageDto` gains `access: AccessDto` (built from `AccessState` in the same
brief lock as the rest). TS mirrors it in `src/lib/ipc.ts` (`AccessDto`,
`FdaState = "granted" | "denied" | "unknown"`). `src/lib/access.ts` turns it
into a row model (pure, tested): `hidden` while `!scanned` or
`blockedCount == 0`; else the title, which buttons to show and the list.

The component is exported as
`export function AccessRow({ access }: { access: AccessDto })` from
`src/app/sections/storage/access-row.tsx`. It reads nothing else from the
store, so SPEC-0020 can mount it anywhere. Until SPEC-0020 merges it sits at
the end of the storage section (below SPEC-0012's line 2). Collapsed, one line,
no colour alarm (neutral text token, an `EyeOff` lucide icon, `aria-hidden`).
The label follows UX §3.4:

```text
│  Lugares que não consigo ver (3)   ›  │
```

Expanded (a native `<button aria-expanded>` disclosure; focus stays on it):

| State | Shows |
| --- | --- |
| some `fullDiskAccess` places, not awaiting | `access.whyFda`, `access.optional`, the three `access.step*` lines (ordered list), **Abrir Ajustes** → `openSystemSettings("fullDiskAccess")` |
| same, `awaitingGrant` | `access.awaiting` and **Reabrir o Breathbar** → `relaunchBreathbar()`, plus **Abrir Ajustes** again (secondary) |
| `downloadsNotAllowed` in the list | that list item gets **Permitir** → `allowDownloads()`, with `access.downloadsNote` |
| `downloadsDenied` | that item's text names the path in words (`access.reason.downloadsDenied`) and gets **Abrir Ajustes** → `openSystemSettings("filesAndFolders")` |
| only `system` places | `access.whySystem`; no button |

Below, a nested **Quais lugares** disclosure lists `displayPath` with its
reason text, then `access.more` when `blockedCount > places.length`. Buttons
use SPEC-0009's `Button` and SPEC-0012's open-target guard and failure line
(`storage.openFailed`; a failed **Permitir** saves nothing and opens nothing, so
it shows `settings.error.save`). Paths are technical, so they stay inside the
disclosure (UX §6). Hidden on `panel:hidden` reset like other disclosures.

**Opt-in only.** The row is the only FDA surface: no notification, no
onboarding mention, no automatic opening of System Settings, no reminder, no
badge on the icon. It never expands by itself.

### 3.7 Downloads opt-in

- `Settings.scan_downloads: bool` (`scanDownloads`, default `false`),
  `#[serde(default)]`, declared **right after `onboarded`** in the canonical
  field order (SPEC-0016 §3.7; `onboarded` is no longer last). Added to
  `Settings`, `SettingsPatch`, the hand-written `Settings::default()`, TS
  `PatchKey`, `DEFAULT_SETTINGS` and `isSettingsView` as SPEC-0015/0016 did.
- `Settings.scan_node_modules: bool` (`scanNodeModules`, default `false`,
  `#[serde(default)]`), declared right after `scanDownloads`, added to the same
  places. It is the FR-40 `node_modules` opt-in (`storage-scanning.md`);
  SPEC-0018's `ScanOptions.node_modules` reads it at the start of each scan
  (SPEC-0018 §3.5). No TCC prompt can follow: the search skips Desktop,
  Documents, Downloads and every `gate` `Skip` path.
- **Canonical order and golden (shared with SPEC-0022, soft merge order).**
  Fields: `… onboarded, scanDownloads, scanNodeModules, autoCheckUpdates`.
  Settings window fieldsets: "Início de sessão" → "Armazenamento" →
  "Atualizações" → "Sobre". Either spec may merge first; each places its own
  pieces at these positions. The spec that merges **second** pins the full
  `to_json(default)` golden in SPEC-0013 AC-1 and retunes `height_for` for
  the tallest state. If this spec merges last the golden is
  `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":false,"scanDownloads":false,"scanNodeModules":false,"autoCheckUpdates":true}`;
  if it merges first, the same string without `"autoCheckUpdates":true`.
- `allow_downloads` (panel capability): `settings::apply::set` with
  `scan_downloads: Some(true)`. The panel still cannot call `set_settings`.
- **Settings window**: a new fieldset "Armazenamento"
  (`settings.storage.title`) **after "Início de sessão"** (SPEC-0016) and
  before "Atualizações" (SPEC-0022) or, while that is absent, "Sobre". Two
  checkboxes, each with its note: `settings.storage.downloads` and
  `settings.storage.nodeModules`. Turning Downloads off just stops the scanner
  from looking; the macOS decision stays (the note says where to change it).
  SPEC-0013's `height_for` is retuned for all three text sizes so the pt-BR
  layout with every fieldset fits without clipping or a scrollbar; SPEC-0013
  AC-15 is re-run.
- **The hook** lives in the shared apply chain, so both paths use it: SPEC-0013
  `apply::set` (and `apply::update` where SPEC-0015/0016 made `set` a wrapper
  of it) gains **step 8a**, after `settings:changed` is emitted:
  `if !old.scan_downloads && new.scan_downloads { privacy::on_downloads_enabled(app) }`.
  `on_downloads_enabled` spawns (injected `Spawn`, as §3.4) one `opendir` +
  `closedir` on `~/Downloads`, so the macOS prompt appears right after the
  user's click and not later during a background scan. `EPERM` →
  `downloads_denied = true`; success → `false`. Then a rescan is requested.
  `false→false`, `true→true` and `true→false` touch nothing. At launch with
  consent on, the scan's own open decides `downloads_denied` (macOS remembers
  the answer, so no new prompt). A recorded denial is re-checked with one
  open + close on panel show and at the start of each scan while consent is
  on; success clears `downloads_denied` (and, on panel show, requests a
  rescan), so an Allow given later in Files and Folders takes effect without
  a relaunch. Same step: `if !old.scan_node_modules &&
  new.scan_node_modules { storage_scan::request_rescan(app,
  RescanWhy::AccessChanged) }` (scope changed, so the 60 s `TooSoon` rule does
  not apply; no file is touched by the hook itself). Turning it off needs no
  rescan: the next scan omits the category. Both hooks request
  `RescanWhy::AccessChanged`.
- `Info.plist` gains `NSDownloadsFolderUsageDescription` (English);
  `macos/pt-BR.lproj/InfoPlist.strings` and `macos/en.lproj/InfoPlist.strings`
  carry both languages, copied by `bundle.macOS.files` to
  `Contents/Resources/*.lproj/`. Entitlements and DR are unchanged.

### 3.8 Strings (both locales)

| Key | pt-BR | en |
| --- | --- | --- |
| `access.title` | Lugares que não consigo ver ({count}) | Places I can't see ({count}) |
| `access.whyFda` | O macOS protege lugares como a Lixeira, o Mail e os backups do iPhone. Para eu medir esses lugares também, dê ao Breathbar Acesso Total ao Disco. | macOS protects places like the Trash, Mail and iPhone backups. To let me measure them too, give Breathbar Full Disk Access. |
| `access.optional` | É opcional: o resto funciona sem isso. Eu só leio tamanhos, nunca o conteúdo, e nada sai do seu Mac. | It's optional: everything else works without it. I only read sizes, never contents, and nothing leaves your Mac. |
| `access.step1` | Clique em Abrir Ajustes. | Click Open Settings. |
| `access.step2` | Ative o Breathbar na lista. Se ele não estiver lá, clique em + e escolha Breathbar em Aplicativos. | Turn on Breathbar in the list. If it isn't there, click + and choose Breathbar in Applications. |
| `access.step3` | Quando o macOS pedir, deixe o Breathbar reabrir. | When macOS asks, let Breathbar reopen. |
| `access.openSettings` | Abrir Ajustes | Open Settings |
| `access.awaiting` | Já ativou? O macOS só libera o acesso depois que o Breathbar reabre. O ícone some por um instante e volta. | Already turned it on? macOS only gives access after Breathbar reopens. The icon disappears for a moment and comes back. |
| `access.relaunch` | Reabrir o Breathbar | Reopen Breathbar |
| `access.whySystem` | O macOS não deixa nenhum app ler estes lugares. | macOS doesn't let any app read these places. |
| `access.list` | Quais lugares | Which places |
| `access.more` | e mais {count} | and {count} more |
| `access.reason.fullDiskAccess` | precisa de Acesso Total ao Disco | needs Full Disk Access |
| `access.reason.downloadsNotAllowed` | não olhei: preciso da sua permissão | not checked: I need your OK |
| `access.reason.downloadsDenied` | você não permitiu em Privacidade e Segurança › Arquivos e Pastas | you didn't allow it in Privacy & Security › Files and Folders |
| `access.reason.system` | protegido pelo sistema | protected by the system |
| `access.allowDownloads` | Permitir | Allow |
| `access.allowDownloadsLabel` | Permitir que o Breathbar meça a pasta Downloads | Let Breathbar measure the Downloads folder |
| `access.downloadsNote` | O macOS vai perguntar se o Breathbar pode acessar a pasta Downloads. | macOS will ask whether Breathbar can access your Downloads folder. |
| `settings.storage.title` | Armazenamento | Storage |
| `settings.storage.downloads` | Medir a pasta Downloads | Measure the Downloads folder |
| `settings.storage.downloadsNote` | Permissão: Privacidade e Segurança › Arquivos e Pastas. | macOS permission: Privacy & Security › Files and Folders. |
| `settings.storage.nodeModules` | Procurar pastas node_modules nos projetos | Look for node_modules folders in projects |
| `settings.storage.nodeModulesNote` | Exceto em Mesa, Documentos e Downloads; demora mais. | Skips Desktop, Documents and Downloads; takes longer. |
| `InfoPlist` `NSDownloadsFolderUsageDescription` | O Breathbar mede o tamanho dos arquivos em Downloads para mostrar o que ocupa espaço. Ele não lê o conteúdo. | Breathbar measures the size of files in Downloads to show what takes up space. It doesn't read their contents. |

`access.*` are panel keys (catalog parity test). `access.title` takes any
`{count}` ≥ 1 (the parenthesised number needs no plural form, SPEC-0006).

### 3.9 FDA survives an update (owner check, SPEC-0024 identity)

Granting FDA changes TCC, so only the owner does it. Gate: SPEC-0024's
identity exists and `scripts/sign-local.sh` passes its keychain probe. Until
then AC-15/AC-16 are "waiting for the owner" and the spec stays *In progress*;
the next spec does not wait.

1. Build A: `scripts/sign-local.sh`; copy the bundle to `/Applications`.
   Record `codesign -d -r-` (DR) and the CDHash.
2. Open it, open the panel: the row shows FDA places. Follow the guide; let
   macOS quit and reopen it (or use **Reabrir o Breathbar**). The log shows
   `privacy: fda=Granted` and the row hides the FDA places.
3. Build B from a later commit (or with a temporary local `version` bump, not
   committed) with `sign-local.sh`: same DR, different CDHash. Quit A, replace
   `/Applications/Breathbar.app` with B the way the updater will (SPEC-0022),
   open it: `fda=Granted` with no visit to System Settings.
4. Record DRs, CDHashes and log lines in §7. If step 3 fails, M5's exit
   criterion fails: the cause goes to the devlog and SPEC-0024 is revisited.

The agent never grants or revokes FDA, never runs `tccutil`, never answers a
prompt, and never opens TCC databases (the probe of §3.4 touches only the four
user-space directories).

### 3.10 Contract deltas in sibling specs

The sibling drafts were aligned with this contract in the cross-spec pass of
2026-12-20 (each has a §9 row): SPEC-0020 uses `storage.access` and
`<AccessRow access={storage.access} />` (no `full_disk_access`, no
`blocked_count`, no `FdaCard`); SPEC-0018 uses `privacy::fda::probe`,
`access_context`, root-only `BlockedPlace`s of this struct, and reads
`scanNodeModules`; SPEC-0022 puts `autoCheckUpdates` after `scanNodeModules`
and "Atualizações" after "Armazenamento" under the soft-merge rule of §3.7.
Still to edit in this spec's implementation PR:

- **SPEC-0013** §3.3: step 8a (§3.7); `height_for` retuned.

## 4. Acceptance criteria

- [x] AC-1: `privacy::fda::probe` (in `privacy/fda.rs`) with a fake opener: probe order exactly
      `Library/Safari`, `.Trash`, `Library/Mail`, `Library/Messages`, all as
      directories under the given home; first success → `Granted` (later
      probes not called); `EPERM` + `ENOENT` → `Denied`; all `ENOENT` →
      `Unknown`; `EACCES` alone → `Unknown`; no path outside the home (no
      `TCC.db`) is ever passed to the opener (it receives the home and a
      relative path). The real opener uses `privacy::nofollow`:
      `openat(home_fd, rel, O_RDONLY|O_DIRECTORY|O_NOFOLLOW_ANY|O_NONBLOCK|O_CLOEXEC)`
      (`nofollow::DIR_FLAGS`), refuses a symlinked ancestor below the home
      (`ELOOP`), and never calls `read` (code review + tests of the constant
      and of a symlinked `~/Library` in a temporary home).
- [x] AC-2: `gate` table tests: every row of §3.3, including look-alikes
      (`~/Desktop2` → `Open`, `~/Documents/../Library/Caches` → `Skip`,
      `~/Library/./Caches` → `Skip`, relative `Library/Caches` → `Skip`,
      `/Volumes/X` → `Skip`, trailing slash, a `.photoslibrary` deep in
      `~/Pictures` → `Skip`), Downloads for all three consent/denied
      combinations, containers **and each FDA-only place** (`~/.Trash`,
      `~/Library/Mail`, `~/Library/Messages/Attachments`,
      `~/Library/Application Support/MobileSync/Backup`) for each `FdaState`:
      `Open` only for `Granted`, else `Blocked(FullDiskAccess)`.
- [x] AC-3: `classify_root_errno` maps per §3.3 for each `FdaState`, for an
      FDA-gated root, `~/Downloads` and another root (`EPERM` → `System`);
      unknown errno → `None`. Scanner test (fixture home): `EPERM` on a
      sub-folder of `Library/Caches` gives no `BlockedPlace` and
      `CategoryResult.unreadable_dirs ≥ 1` (SPEC-0020 AC-1 asserts the
      resulting `complete: false`); the blocked list holds one entry per
      catalog unit (`mailMessages` gives at most two: its parts); with `fda:
      Denied` the walker's attempted-path record has no FDA-only or
      container path.
- [x] AC-4: `refresh`: `AccessState::default()` has `fda == Unknown` and
      `checked_at == None`. `BeforeScan` runs the probe on the caller's thread
      (the probe job records `std::thread::current().id()`, equal to the
      caller's) and returns the probed value, which the scan's
      `AccessContext` uses before any `gate` call. `Launch`/`PanelShown` hand
      the job to the injected spawner (assert it was used, and the recorded
      thread id differs from the caller's). A change publishes exactly one
      snapshot with a higher `seq`, logs one `privacy: fda=` line and requests
      one rescan (none for `BeforeScan`); no change publishes nothing;
      `Granted` clears `awaiting_grant`.
- [x] AC-5: `settings_url` returns exactly the two URLs of §3.5; JS
      `"fullDiskAccess"` and `"filesAndFolders"` deserialise; other strings are
      rejected; a successful FDA open sets `awaiting_grant`.
- [x] AC-6: `AccessDto` JSON round trip with keys `fda`, `awaitingGrant`,
      `scanned`, `places`, `blockedCount`; `fda` serialises only as
      `granted`/`denied`/`unknown`; `display_path` replaces the home prefix
      with `~` and nothing else; at most 20 places, `blockedCount` counts all.
- [x] AC-7: `access.ts` row model (Vitest): hidden when not scanned or empty;
      each state of the §3.6 table gives its texts and buttons; the title is
      "Lugares que não consigo ver (1)" / "(3)".
- [x] AC-8 (axe: structural checks instead, §8): `AccessRow({ access })` (Vitest, both locales, props only, no
      store): collapsed by default; Enter and Space expand; buttons call
      `open_system_settings { pane: "fullDiskAccess" }`, `relaunch_breathbar`,
      `allow_downloads`, `open_system_settings { pane: "filesAndFolders" }`;
      the `downloadsDenied` item names "Privacidade e Segurança › Arquivos e
      Pastas"; failure shows `storage.openFailed`, or `settings.error.save` for
      `allow_downloads`; reset on `panel:hidden`;
      axe has no violations.
- [x] AC-9: Settings: `scanDownloads` and `scanNodeModules` default `false`;
      the hand-written `Settings::default()` equals
      `from_json("{\"version\":1}")`; field order puts `scanDownloads` right
      after `onboarded` and `scanNodeModules` right after it (and
      `autoCheckUpdates` after both when SPEC-0022 is in); the golden of §3.7
      for the merge order that happened is pinned in SPEC-0013 AC-1; patches
      accepted; the "Armazenamento" fieldset renders after "Início de sessão"
      and before "Atualizações" (when present) or "Sobre", in both locales;
      each checkbox calls `set_settings` with only its field.
- [x] AC-10: Downloads hook (fake opener, injected spawner): `allow_downloads`
      and `set_settings { scanDownloads: true }` each, from `false`, run
      exactly one `opendir` of `~/Downloads` through the spawner and request
      one rescan; `false→false`, `true→true` and `true→false` run no opener
      call and request nothing; `EPERM` sets `downloads_denied`.
      `scanNodeModules` `false→true` requests exactly one
      `RescanWhy::AccessChanged` rescan and calls no opener; other
      transitions request nothing.
- [x] AC-11: ACL: `relaunch_breathbar` and `allow_downloads` are in the app
      manifest and only in `capabilities/main.json`; SPEC-0013's capability
      test passes; CSP unchanged. Exit rule: a test (or a CI grep over
      `src-tauri/src`) checks that every `RunEvent::ExitRequested` handler
      exempts `RESTART_EXIT_CODE` from `prevent_exit`.
- [x] AC-12: Locale parity passes with the §3.8 keys; the bundle's
      `Info.plist` has `NSDownloadsFolderUsageDescription` and
      `Contents/Resources/{en,pt-BR}.lproj/InfoPlist.strings` exist.
- [ ] AC-13 (part: launch probe and a fixture-home scan, §7; real-home scan and FDA list: owner): **No prompt without opt-in** (agent, bundle build): with
      `scanDownloads` off, launch, open the panel, run a full scan, open the
      row. `log show --last 15m --predicate 'subsystem == "com.apple.TCC"'`
      has no `preflight=no` request and no request for
      `kTCCServiceSystemPolicy{DesktopFolder,DocumentsFolder,DownloadsFolder,RemovableVolumes,NetworkVolumes,AppData}`
      attributed to Breathbar; no prompt is on screen. If one appears, the
      agent leaves it unanswered and records a failure. **Read-only listing
      check** (§3.1-4): before and after the run, the agent records whether
      Breathbar has a row in Full Disk Access (a screenshot of the pane, or the
      TCC log for `kTCCServiceSystemPolicyAllFiles` entries attributed to
      Breathbar), never opening TCC.db and never toggling anything. If a row
      appears, AC-13 moves to the owner checklist (or runs only on the
      SPEC-0024-signed debug build, so ad-hoc identities don't pile up), and
      the result is recorded in §7 and §3.1-4.
- [ ] AC-14: The **Abrir Ajustes** button opens System Settings at Privacy &
      Security › Full Disk Access on macOS 27 (and on 14/15 if available).
      `filesAndFolders` opens Files and Folders, **or** (accepted fallback)
      Privacy & Security at its top; §7 records which. Screenshot or owner
      check.
- [ ] AC-15: **Owner**: with a signed build, granting FDA and reopening flips
      the log to `fda=Granted`, the FDA places disappear from the row, and the
      rescan shows the Trash/Mail sizes; **Reabrir o Breathbar** relaunches
      with the icon back within 5 s.
- [x] AC-16: **Owner**: §3.9 steps 1–4 pass (FDA survives an update signed
      with the same certificate; M5 exit criterion, input to M6's).
- [ ] AC-17: **Owner**: turning on Downloads (Permitir, and separately the
      Settings checkbox) shows the macOS Downloads prompt right after the
      click, with the purpose string in the current language; "Don't Allow"
      gives the `downloadsDenied` item; "Allow" makes Downloads appear in the
      scan.
- [x] AC-18: Every new file is under 400 lines; `cargo clippy -D warnings`,
      `cargo test`, `bun run test`, typecheck and build pass.
- [x] AC-19: Debug override, UI side: for each fake value and each real probe
      value (fake opener), `AccessDto.fda` equals the fake; with no fake it
      equals the real value.
- [ ] AC-20 (part: heights measured in the preview, §7; on screen: owner): Settings window (screen; agent through an already-granted
      screen tool, else owner, §5): at text size "Muito grande" in pt-BR
      every fieldset ("Armazenamento" included) shows unclipped; the window
      fits the work area (`fitted_height`) and, where `height_for` exceeds
      it, the content scrolls and every group is reachable; SPEC-0013 AC-15
      re-run at all three sizes.
- [x] AC-21: Debug override, scanner side (`access_context`, table): real
      `Granted` + fake `denied` or `unknown` (real home) → context `fda` is
      the fake, `gate(~/.Trash)` and `gate(~/Library/Containers/x)` are
      `Blocked(FullDiskAccess)`; real `Denied` + fake `granted` without
      `BREATHBAR_SCAN_HOME` → context `Denied` and one `warn!`, no container
      or FDA-only path reaches the opener; real `Denied` + fake `granted`
      with `BREATHBAR_SCAN_HOME` → context `Granted`; `fake: None` → the
      real value. A release build has no code path that reads the variable
      (grep under `cfg(debug_assertions)`).

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1–AC-6, AC-10, AC-19, AC-21 | `privacy::tests` (incl. `privacy::fda`), `storage_scan` fixture tests, `system_links` tests, `panel_dto::storage` tests, settings apply tests | yes |
| AC-7, AC-8 | `src/lib/access.test.ts`, `access-row.test.tsx` with fixtures | yes |
| AC-9, AC-11, AC-12 | settings tests, `capabilities.test.ts`, exit-rule test/grep, locale parity; `plutil` on the built bundle | yes / manual for the bundle |
| AC-13 | agent on a `bun tauri build --debug` bundle (or `sign-local.sh --debug` when the identity exists), log query and read-only FDA list check in §7 | no |
| AC-14, AC-20 | agent only through a screen tool that is already granted (the agent never makes a new Screen Recording or other TCC grant); otherwise the step moves to the owner checklist | no |
| AC-15–AC-17 | owner checklist (new SPEC-0019 section, ~15 min) | no |
| AC-18 | CI | yes |

A `#[ignore]` live test `privacy::tests::live_probe` prints the real
`FdaState` for the process running it (no assertion).

## 6. Risks and open questions

- **Containers.** Reporting Docker's container root as unseen without FDA
  hides Docker's disk image from users who skip FDA. SPEC-0018 may test one
  non-sandboxed container (Docker) on a build without FDA with the AC-13 log
  query and, if no request appears, narrow the rule with a dated change here.
- **Probe signal.** The probe uses four user-space FDA directories, never the
  system TCC.db (EDR/MDM signal; false `Granted` with SIP off). If a future
  macOS stops protecting one of them, it could give a false `Granted`; the
  gate's only extra exposure then is containers, and AC-15 (owner, with and
  without FDA) would catch it. Requiring two probes to agree was considered and
  not taken: one success is already strong because all four are FDA-class.
- **Listing side effect (§3.1-4).** Unverified whether probing adds a
  switched-off Breathbar row to Full Disk Access; AC-13 checks it read-only
  and moves to the owner if it does.
- **Files and Folders anchor** rests on search terms only (§3.1-3); AC-14
  accepts the Privacy & Security fallback and the text names the path.
- **Older macOS.** The legacy anchor is believed to work on 14/15 (same id
  since 13) but is only verified on 27 (AC-14).
- **Relaunch.** `open -n` briefly runs two instances; SPEC-0002's Reopen path
  is not triggered (`-g`, background). If launch at login (SPEC-0016), any
  single-instance logic or an `ExitRequested` handler changes, re-check AC-11
  and AC-15.
- **Downloads prompt while the panel is open.** The panel may close when the
  alert takes focus; the row's state is recomputed on the next show.
- **Decided (cross-spec pass, 2026-12-20):** FDA-only places are blocked by
  `gate` without FDA (no reliance on a silent `EPERM`); `BREATHBAR_FAKE_FDA`
  drives the UI and can only narrow the scan context; the `node_modules`
  opt-in setting lives here, in the same fieldset as Downloads; the probe is
  `privacy::fda::probe`.
- **Decided (review, UNCERTAIN items):** the count field is named
  `blockedCount` (SPEC-0020 already used that name), and the row label follows
  UX §3.4 rather than changing the UX doc.

## 7. Verification

```bash
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
npx -y bun@1.4.5 install --frozen-lockfile && npx -y bun@1.4.5 run typecheck && npx -y bun@1.4.5 run test && npx -y bun@1.4.5 run build
npx -y bun@1.4.5 tauri build --debug
B=src-tauri/target/debug/bundle/macos/Breathbar.app/Contents
plutil -extract NSDownloadsFolderUsageDescription raw $B/Info.plist; plutil -p $B/Resources/{en,pt-BR}.lproj/InfoPlist.strings
S=<scratchpad>/bb0019   # fixture home: .Trash, Library/Mail/V10, Library/Caches/a, Downloads, .npm
open -n --stdout $S/out.log --env BREATHBAR_SETTINGS=$S/settings.json --env BREATHBAR_DISK_HISTORY=$S/disk-history.json \
  --env BREATHBAR_SCAN_HOME=$S/home --env BREATHBAR_SCAN_CACHE=$S/cache.json --env BREATHBAR_SCAN_DELAY_SECS=5 "$PWD/src-tauri/target/debug/bundle/macos/Breathbar.app"
/usr/bin/log show --start "2026-12-20 19:23:50" --predicate 'subsystem == "com.apple.TCC"' --style compact
```

Results (2026-12-20, macOS 27.0.1, ad-hoc debug bundle):

| AC | Result |
| --- | --- |
| AC-1 | Pass. `privacy::tests::{probe_order_and_results, real_opener_flags, real_opener_refuses_symlinked_ancestor}` (SPEC-0018's, unchanged). |
| AC-2 | Pass. `privacy::tests::{gate_skip_rows_and_look_alikes, gate_downloads_consent, gate_fda_places_and_containers}`. |
| AC-3 | Pass. `privacy::tests::classify_root_errno_table`; scanner side `storage_scan::live_tests::{ac4_blocked_places_are_never_touched, ac4_unreadable_root_and_sub_folder}` (one entry per unit, no FDA-only or container path attempted with `Denied`, a sub-folder error only adds `unreadable_dirs`). |
| AC-4 | Pass. `privacy::hooks_tests::{before_scan_probes_on_the_caller_thread_and_returns_the_value, launch_and_panel_shown_use_the_spawner, a_change_publishes_once_and_requests_one_rescan, a_grant_before_a_relaunch_rescans_against_the_cached_report, wants_rescan_table, a_fake_denial_does_not_rescan_forever}`; `panel_feed::tests::republish_bumps_seq_and_carries_access` (one snapshot, `seq + 1`). The `privacy: fda=` line was seen in the bundle run (below). |
| AC-5 | Pass. `system_links::tests::privacy_panes_and_urls`, `privacy::hooks_tests::opening_the_fda_pane_sets_awaiting_grant`. |
| AC-6 | Pass. `panel_dto::storage::access_tests::{json_keys_and_values, fda_words_only, display_path_replaces_only_the_home_prefix, at_most_twenty_places_but_all_counted, not_scanned_until_the_first_scan}`; `storage_scan::worker::tests::blocked_places_survive_a_relaunch_through_the_cache` (`scanned` and the places come back from the cache). |
| AC-7 | Pass. `src/lib/access.test.ts` (8 tests). |
| AC-8 | Pass with a substitute for axe (no axe package in the repo, and the spec allows no new npm package): `access-row.test.tsx` checks a native `<button type="button" aria-expanded aria-controls>`, decorative icons `aria-hidden`, the Permitir button's two descriptions, names in both locales, the four commands, the "Privacidade e Segurança › Arquivos e Pastas" text, `storage.openFailed`, and the reset on `panel:hidden` inside the storage section. Enter/Space: a native button (jsdom does not synthesise key activation), as SPEC-0012 AC-6. |
| AC-9 | Pass. `settings::tests::{defaults_and_exact_default_json, storage_opt_ins_default_off_and_follow_tray_metric, storage_opt_in_patches_change_only_their_field}`, `src/lib/settings.test.ts`, `src/settings-window/storage-fieldset.test.tsx`, `settings-app.test.tsx` (four groups in order). Golden for the merge order that happened (§8): `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","scanDownloads":false,"scanNodeModules":false}`. |
| AC-10 | Pass. `privacy::hooks_optin_tests::{downloads_hook_runs_one_open_and_one_rescan_from_false_only, node_modules_hook_requests_one_rescan_and_opens_nothing, allow_downloads_runs_the_apply_chain_and_step_8a, allow_downloads_and_set_are_wired_to_the_hook}`: `allow_downloads_patch()` through the real chain (`apply::set_with`, what `apply::set` runs) gives one spawned job, one open of `~/Downloads` and one rescan from `false`, nothing when already `true`; the `allow_downloads` → `apply::set` → step 8a wiring is pinned by a source check. Re-check after a denial: `a_denial_allowed_later_is_lifted_on_panel_show`, `recheck_touches_nothing_unless_opted_in_and_denied`. |
| AC-11 | Pass. `privacy::hooks_tests::{new_commands_are_panel_only, exit_requested_handlers_exempt_restart}`, `src/lib/capabilities.test.ts`, `system_links::tests::acl_lists_commands`. CSP unchanged (`tauri.conf.json` diff only adds `bundle.macOS.files`). There is no `ExitRequested` handler in `src-tauri/src` today. |
| AC-12 | Pass. Locale parity test; the bundle's `Info.plist` has `NSDownloadsFolderUsageDescription`; `Contents/Resources/{en,pt-BR}.lproj/InfoPlist.strings` exist with both texts (`plutil -p`). `privacy::tests::downloads_purpose_string_in_both_languages` pins the sources. |
| AC-13 | Part. The agent may not scan the real home (session rule), so it ran its own bundle with `BREATHBAR_SCAN_HOME` on a fixture tree, temp settings, history and cache: log `privacy: fda=Denied (was Unknown, Launch)` 26 ms after start, then `scan: Daily done … fullDiskAccess=false, 6 categories, 4 blocked` (Trash, Downloads, DeviceBackups, MailMessages). TCC log for that pid: one `kTCCServiceSystemPolicyAllFiles` request from sandboxd with `preflight=no`, `authValue=0`, `authReason=5` (the Launch probe; same as SPEC-0018's observation in §9), and WebKit's `preflight=yes` checks (Camera, Microphone, ListenEvent, DeveloperTool); **no `AUTHREQ_PROMPTING`**, no prompt on screen. The real-home full scan and the before/after FDA-list check (whether the probe adds a switched-off row, §3.1-4) are owner checks. |
| AC-14 | Owner (the agent never opens the privacy panes on this Mac). |
| AC-15, AC-17 | Owner (§3.9). |
| AC-16 | Pass (2026-12-20, owner's Mac): FDA granted to 0.0.0 in /Applications kept after the in-app update to 0.0.1 (`privacy: fda=Granted` after relaunch), SPEC-0022 AC-15 run (`updater-e2e.sh --owner`). |
| AC-18 | Pass. Largest new file `privacy/hooks.rs` 270 lines (after the code review split of `hooks_tests.rs`); clippy `-D warnings`, `cargo test` (408 passed, 16 ignored), Vitest (40 files, 662 tests), typecheck, build and `bun tauri build --debug --no-bundle` clean. |
| AC-19 | Pass. `panel_dto::storage::access_tests::ui_follows_the_debug_fake`. |
| AC-20 | Part. Dev preview (`?window=settings&mode=c`, 440 pt, one-line error shown), after the code review fix (one-line storage notes): pt-BR 744 / 900 / 1065 pt (en 724 / 900 / 1018) → `height_for` 765 / 925 / 1092 (one more error line). On a 900 pt screen with the Dock (work area 800) Normal is not clamped (765 + 28 ≤ 800, `settings_window::tests::the_default_size_is_not_clamped_on_a_900_pt_screen`); Grande and Muito grande clamp to 772 and scroll there. On-screen check: owner. |
| AC-21 | Pass. `privacy::tests::{access_context_fake_only_narrows, fake_fda_is_read_only_in_debug_builds}`; `hooks::refresh_now` uses the non-logging `context_fda` for its comparison. |

The agent's instance was quit with `pkill -f <worktree>/…/Breathbar.app`; no
`settings.json` was written in the scratch folder (no change was made) and
the real settings, disk history and home were never touched.

## 8. Implementation log

- **Done:** `privacy/hooks.rs` (`Env`/`Spawn` seams, `refresh_now`,
  `refresh_with`, `refresh`, `wants_rescan`, `note_settings_opened`,
  `on_downloads_enabled`, `on_settings_changed`, `allow_downloads`,
  `relaunch_breathbar`); `AccessState` gains `awaiting_grant`, `scan_home`,
  `fake`; `Trigger::{Launch, PanelShown}`; `context_fda`;
  `SettingsPane::{FullDiskAccess, FilesAndFolders}`; `StorageDto.access`
  (`AccessDto`, `BlockedPlaceDto`, `build_access`, `display_path`);
  `panel_feed::republish`/`bump_seq`; `Settings.scan_downloads`/
  `scan_node_modules` and the scanner reading both; step 8a; setup and
  `panel::show` triggers; Info.plist purpose string and `InfoPlist.strings`;
  frontend `access.ts`, `AccessRow`, `StorageFieldset`, IPC wrappers, the
  `snapshot-access` fixture, strings (§3.8) in both locales.
- **Deviations:**
  - **Merge order.** SPEC-0015, SPEC-0016 and SPEC-0022 are not on `main`:
    there is no `onboarded`, "Início de sessão", "Atualizações" or "Sobre". The
    two fields follow `trayMetric` (the last field today) and the fieldset is
    the last one. The spec that adds `onboarded` must keep
    `…, onboarded, scanDownloads, scanNodeModules` and move the fieldset after
    "Início de sessão"; the second of 0019/0022 pins the full golden (§3.7).
    `Settings::default()` stays derived (the hand-written one comes with
    SPEC-0015); AC-9 asserts it equals `from_json({"version":1})`.
  - **File layout.** The triggers, hooks and the two commands live in
    `privacy/hooks.rs` (+ `hooks_tests.rs`) rather than `privacy.rs`, to keep
    files small; `AccessDto` tests are in `panel_dto/access_tests.rs`.
  - **`AccessState` extras.** `scan_home` (the home the blocked roots are
    below, so `display_path` works with `BREATHBAR_SCAN_HOME`) and `fake` (the
    debug `FakeFda`, so the UI can follow it). `BREATHBAR_FAKE_FDA` is still
    read once in SPEC-0018's `#[cfg(debug_assertions)] ScanConfig::from_env`
    (where its test pins it), not in `lib.rs`; `setup` copies it into
    `AccessState`.
  - **When a refresh asks for a rescan** (`wants_rescan`): never for
    `BeforeScan` or while a scan runs; with a last report, when what it saw
    (`full_disk_access`) differs from the context now; without one, on a real
    change but not on the first probe. Reason: the first `Launch` probe always
    "changes" `Unknown` → `Denied`, which would otherwise scan at every launch,
    and after the relaunch that applies a grant the cached report (no FDA)
    would otherwise wait up to a day (AC-15 expects the rescan).
  - `BlockedPlaceDto.category`/`part` are the typed `CategoryId`/`PartId`
    (same camelCase JSON as the strings of §3.6).
  - `on_downloads_enabled` opens `Downloads` below the scanner's home (the
    fixture home in debug runs, else the real home); an errno other than
    `EPERM` leaves `downloads_denied` unchanged and still rescans.
  - axe is not a dependency; AC-8 uses structural checks (§7).
- **Code review fixes (2026-12-20):**
  - The FDA row stayed hidden after a relaunch for up to a day:
    `access.blocked` was set only by a scan in this run, and with a recent
    cache that agrees with the probe no scan runs. The cache now also keeps
    the blocked units as ids only (`blocked: [{category, part, reason}]`, no
    path, NFR-4; `storage_scan::cache::BlockedUnit`), and `load_cache_into`
    rebuilds `access.blocked` with each unit's first catalog root (the
    `*DeviceSupport` glob shows as `~/Library/Developer/Xcode`). A cache
    written before this fix has no `blocked` key and keeps the old behaviour
    until the next scan. `Env::save` takes the units.
  - A Downloads denial was final for the run: `privacy::hooks::recheck_downloads`
    (opt-in on and `downloads_denied` set → one open + close; success clears
    the flag) runs in the `PanelShown` job (then requests a rescan) and at the
    start of each scan. `hooks::Env` gains `scan_downloads()`.
  - AC-10 is tested through the apply chain: `apply::set` is now
    `set_with(state, patch, steps 4–8, hook 8a)`; the hook tests moved to
    `privacy/hooks_optin_tests.rs`, the fakes to `privacy/hooks_fakes.rs`.
  - The Settings window scrolled at the default size on a 1440x900 screen
    with the Dock (SPEC-0013 AC-15): both storage notes are one line now
    (§3.8 strings shortened; a Vitest check caps them at 58 characters), and
    `height_for` is 765 / 925 / 1092. Grande now also clamps on that screen
    (925 > 772), as Muito grande did before; recorded here and in SPEC-0013.
- **Problems → solutions:** see the devlog. The ordered steps lost their
  numbers (Tailwind preflight resets `list-style`): `.access-steps` sets
  `list-style: decimal`. `log` in the agent's zsh is a builtin: the TCC query
  needs `/usr/bin/log`.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M5 |
| 2026-12-20 | Revised after independent review | (1) One FDA contract owned here: `StorageDto.access: AccessDto` with `fda` `granted`/`denied`/`unknown`, `blockedCount`, exported `AccessRow({ access })`; SPEC-0020's `full_disk_access`/`FdaDto`/`"missing"`/`blocked_count`/`FdaCard` replaced (§3.10); row label follows UX §3.4 ("Lugares que não consigo ver (N)"). (2) Settings: "Armazenamento" is a new fieldset after "Início de sessão"; `scanDownloads` after `onboarded`; hand-written `Default`, full golden re-pinned, `height_for` retuned; AC-20; UX §4 line in files table. (3) Downloads hook is step 8a of SPEC-0013's apply chain (`privacy::on_downloads_enabled`), covering `allow_downloads` and `set_settings`; AC-10 covers both and the no-op transitions. (4) Probe drops TCC.db and reuses SPEC-0018's `fda::probe` (Safari, .Trash, Mail, Messages), extended to three values. (5) `AccessState::default().fda == Unknown`; `refresh(BeforeScan)` is synchronous and returns the value the scan uses; only Launch/PanelShown spawn. (6) §3.1-4 listing claim marked unverified; AC-13 gains a read-only before/after FDA-list check. (7) `Privacy_FilesAndFolders` evidence recorded as weaker; AC-14 accepts the fallback; denied item names the path. (8) `gate` skips relative and `.`/`..` paths, no normalisation. (9) AC-4 tests thread ids/injected spawner instead of `MainThreadMarker`. (10) SPEC-0022 exit rule cited; AC-11 guards it. (11) `BREATHBAR_FAKE_FDA` changes only the UI; AC-19. (12) One `BlockedPlace` per catalog unit; sub-folder errors only mark `complete: false`; `fullDiskAccess` only for FDA-gated roots | Independent review findings (contract mismatch with SPEC-0020, settings integration, hook location, probe target, race on scan start, unverified TCC side effect, deep-link evidence, path normalisation, vacuous test, relaunch exit rule, debug override prompt risk, blocked-place granularity) |
| 2026-12-20 | Cross-spec consistency pass (M5/M6) | Probe is `privacy/fda.rs` `pub fn probe(home, &dyn Opener) -> FdaState` (§3.2, §3.4, AC-1), no `storage_scan::fda`, no `BREATHBAR_SCAN_FDA`; `gate` blocks FDA-only places (`.Trash`, Mail, Messages, MobileSync, Safari) without touching them unless `fda == Granted`, "catalog gate" wording removed (§3.3, AC-2, AC-3); root-only `BlockedPlace { category, part, root, reason }` per `(category, part)`, gated or errored sub-folders only in `unreadable_dirs`, ids `deviceBackups`/`mailMessages` (§3.3); new `access_context` builds every context; `BREATHBAR_FAKE_FDA`: UI follows the fake, context narrows only (`denied`/`unknown` anywhere, `granted` only with `BREATHBAR_SCAN_HOME`), AC-19 split into UI and new AC-21; AC-3 asserts `unreadable_dirs`, `complete: false` moved to SPEC-0020 AC-1; `Settings.scan_node_modules` opt-in with checkbox, strings, rescan hook (§2, §3.7, §3.8, AC-9, AC-10); field order `… onboarded, scanDownloads, scanNodeModules, autoCheckUpdates`, fieldsets "Início de sessão" → "Armazenamento" → "Atualizações" → "Sobre", soft merge with SPEC-0022 (second pins golden, retunes `height_for`); §3.10 reduced to the SPEC-0013 delta (siblings aligned); screen checks: agent only through an already-granted tool, else owner | Verified cross-spec findings (SPEC-0018/0019/0020/0022 contract mismatches, FR-40 opt-in had no owner) |
| 2026-12-20 | §3.3: `Skip` rows for the Apple media caches under `~/Library/Caches` (added by SPEC-0018's implementation, which writes `gate` first). Observation for §3.1-2 / AC-13: on the debug bundle the probe produced one `kTCCServiceSystemPolicyAllFiles` request with `preflight=no` from sandboxd (result `authValue=0`, no `AUTHREQ_PROMPTING`), so "no `preflight=no` request at all" does not hold for the app; AC-13 should look for `AUTHREQ_PROMPTING` | SPEC-0018 AC-12/AC-13 bundle run: one MediaLibrary prompt 24 ms into the `appCaches` walk |
| 2026-12-20 | §3.4, AC-1: the probe is `openat(home_fd, rel, O_RDONLY\|O_DIRECTORY\|O_NOFOLLOW_ANY\|O_NONBLOCK\|O_CLOEXEC)` via `privacy::nofollow` (home opened once, followed); `Opener::open_dir(home, rel)` | Aligns the text with SPEC-0018's code review fix: `O_NOFOLLOW` only refused a symlink in the last component, so a symlinked `~/Library` could be followed out of the home |
| 2026-12-20 | Implemented; status In progress (owner checks pending) | AC-1–AC-12, AC-18, AC-19, AC-21 pass (AC-8 with structural checks instead of axe); AC-13 and AC-20 in part; AC-14–AC-17 owner (§7). Deviations in §8: fields after `trayMetric` and fieldset last (SPEC-0015/0016/0022 not merged), `privacy/hooks.rs`, `AccessState.scan_home`/`fake`, `wants_rescan` rule (no rescan on the first probe; rescan when the last report disagrees), typed ids in `BlockedPlaceDto`, `height_for` 805 / 950 / 1145 |
| 2026-12-20 | Code review fixes | (1) The blocked places are cached as ids and restored at launch, so the row is not hidden after a relaunch (§3.10 `scanned` comment, §8). (2) A Downloads denial is re-checked on panel show and at scan start while consent is on (§3.7). (3) AC-10 runs `allow_downloads_patch()` through `apply::set_with` (§7). (4) Storage notes shortened to one line (§3.8), `height_for` 765 / 925 / 1092, Normal fits a 900 pt screen with the Dock (§7 AC-20); each with a regression test |
| 2026-12-20 | Changed by SPEC-0020 | §3.6: `<AccessRow access={storage.access} />` moved from the section end to SPEC-0020's slot (after the category list, before the scan line and Detalhes); the component is unchanged. `access-row.test.tsx`'s placement test asserts the new slot | Storage section v2 (SPEC-0020 §3.3) |
| 2026-12-20 | AC-16 Pass: Full Disk Access granted to 0.0.0 in /Applications survived the in-app update to 0.0.1 (log `fda=Granted` after the relaunch; SPEC-0022 AC-15 run) | Owner run of `updater-e2e.sh --owner` |
| 2026-12-21 | AC-20: "no scrollbar" replaced by "fits the work area, content scrolls where `height_for` exceeds it, every group reachable"; §7 records AC-16's pass (was only in §9) | Docs refresh: Grande and Muito grande clamp and scroll (§7 AC-20 row); §7 and §4 disagreed on AC-16 |
| 2026-12-24 | §3.6, AC-8: a failed **Permitir** shows `settings.error.save` | Post-release audit: it said "Não consegui abrir os Ajustes do Sistema", which the button never tries |
