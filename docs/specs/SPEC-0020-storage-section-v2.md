# SPEC-0020: Storage section v2

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending); category sentences, "Mostrar todas" and Detalhes superseded by [SPEC-0025](SPEC-0025-visual-refresh.md) (2026-12-21); approved in autonomous mode, 2026-12-20 |
| Milestone | M5 |
| Requirements | FR-17, FR-33; FR-41 (the on-demand trigger and the "last checked" time); supports FR-42 (places SPEC-0019's `AccessRow`), FR-12 (the verdict's storage suggestion now leads here), FR-20, FR-62, NFR-3 (category sizes), NFR-4, NFR-5, NFR-6, NFR-10. **Not** FR-34: nothing is deleted, moved or emptied |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md) (no network), [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md) (TCC grants and signed builds) |
| Depends on | SPEC-0009 (snapshot envelope, store, `viewEpoch` remount, fixtures, `Section`/`Button`, `format.ts`), SPEC-0010 (`formatDuration`, `elapsed`, storage suggestion), SPEC-0012 (`StorageDto` and its builder, section layout, `system_links.rs` main-thread helper, `HideReason::Handoff`, the section's status line, `useOpenTarget`), SPEC-0018 (scanner: `ScanState`, cached `ScanReport`, `request_rescan`), SPEC-0019 (`StorageDto.access: AccessDto`, `AccessRow`, `privacy::gate`, `access_context`, `privacy::fda::probe`, the `scanNodeModules` opt-in). **Merge order:** after SPEC-0012, SPEC-0018 and SPEC-0019 |
| Branch / PR | `spec/0020-storage-section-v2` / #35 |
| Created / Done | 2026-12-20 / implemented 2026-12-20, owner checks pending |

## 1. Summary

The Storage section gains the M5 part of UX §3.4: a list of what takes the most
space, by category (Downloads, Xcode, Trash, …), each with its size, one
everyday sentence saying what it is, and **Mostrar no Finder**. Under the list:
when the folders were last checked, a **Verificar de novo** button, and, when
macOS keeps Breathbar out of some places, SPEC-0019's "places I can't see"
row (`AccessRow`).
SPEC-0012's bar, headline, forecast and Detalhes stay exactly as they are.

```text
│  Armazenamento  [Gerenciar armazenamento]  │   ← SPEC-0012, unchanged
│  ▓▓▓▓▓▓▓▓▓▓▓▓▓░░▒  38 GB livres            │
│  de 494 GB · enche em ~12 dias             │
│  O que mais ocupa espaço                   │   ← h3, this spec
│  Downloads                        30 GB    │
│  Arquivos baixados…   Mostrar no Finder    │
│  Xcode                            22 GB    │
│  Lixeira                          12 GB    │
│  [Mostrar todas (7)]                       │
│  Lugares que não consigo ver (2)   ›       │   ← SPEC-0019's AccessRow
│  Verificado há 3 h · Verificar de novo     │
│  Detalhes                                  │   ← SPEC-0012
```

"Show in Finder" goes through a Rust command that takes a **category id**, never
a path: Rust looks the paths up in the latest scan result (the allow-list), so
the WebView can make Breathbar reveal only folders the scanner itself measured.
Revealing only selects or opens a folder in Finder; nothing is opened with
another app, run, moved or deleted.

## 2. Scope

**In scope**
- `StorageScanDto` added to SPEC-0012's `StorageDto` (`scan` field) and its
  builder `panel_dto/storage_scan.rs`: filtering, sorting, `revealable`
  (§3.2).
- Commands `reveal_in_finder { category }` and `rescan_storage` (both defined
  and registered by this spec), their ACL and tests; the pure reveal plan
  (§3.4, §3.5).
- Components: category list, scan status line, placement of SPEC-0019's
  `AccessRow` (§3.3).
- The verdict's storage suggestion scrolls to the list once a result exists
  (§3.6). Catalog keys `storage.scan.*` and `storage.category.*` (§3.7).
- Fixtures for every scan state (§3.8).

**Out of scope**
- Scanning (paths, sizes, budget, cache, schedule): SPEC-0018. Full Disk
  Access detection, `StorageDto.access`, `AccessRow`, its pane, and the
  Downloads and `node_modules` opt-in settings: SPEC-0019. SPEC-0012's bar,
  headline, chip, Detalhes, manage button, footer.
- Any cleanup or "empty Trash" (FR-34, P2): no control here changes a file.

## 3. Design

### 3.1 Files

| File | Content | Size |
| --- | --- | --- |
| `src-tauri/src/panel_dto/storage_scan.rs` | DTOs, `StorageScanDto::build`, tests | ~200 |
| `src-tauri/src/panel_dto/storage.rs` | + `scan` field, `build` gains the scan input | +15 |
| `src-tauri/src/panel_dto.rs` | `panel_dto::build` gains the scan input (a `ScanState` clone: `Option<Arc<ScanReport>>` + scan flags, and the `AccessContext` from `privacy::access_context`), passed to `storage::build` | +10 |
| `TrayPublisher::publish` (SPEC-0009 §3.2) and `get_snapshot` (`commands.rs`) | the two call sites read the scan input **under the same brief `AppState` lock** they already take (an `Arc` clone and a few flags, no new lock, no nesting) | +10 |
| `src-tauri/src/storage_actions/mod.rs` | `reveal_in_finder`, the `rescan_storage` command and its ack (§3.5), AppKit calls, ACL test | ~180 |
| `src-tauri/src/storage_actions/reveal_plan.rs` | pure `reveal_plan` (gate first, then `exists`) + tests | ~160 |
| `system_links.rs`, `lib.rs`, `commands.rs`, `build.rs`, `capabilities/main.json` | helper made `pub(crate) on_main_sync`; register, manifest, grants | small |
| `src/lib/ipc.ts` | + scan types, `revealInFinder`, `rescanStorage` | +40 |
| `src/lib/storage-scan.ts` (+ `.test.ts`) | `scanPhase`, `visibleRows`, `rowSizeText` | ~100 |
| `src/app/sections/storage/category-list.tsx` (+ `.test.tsx`) | heading, rows, show all | ~160 |
| `src/app/sections/storage/scan-status.tsx` (+ `.test.tsx`) | last checked, rescan, announcements | ~120 |
| `storage-section.tsx`, `panel-store.ts`, SPEC-0010's suggestion, `storage.css` | mount + `<AccessRow access={storage.access} />` slot (moved from the section end, SPEC-0019 §3.6); `storageFocus` (§3.6); row grid (`var()` only) | +80 |
| `src/test/fixtures/*.json` | `storage.scan` in every fixture; 4 new files (§3.8) | small |
| `locales/pt-BR.json`, `locales/en.json` | §3.7 | +40 each |

No new crate, npm package or Cargo feature: `NSWorkspace`, `NSURL`, `NSArray`,
`NSString` are already enabled (`Cargo.toml`). Verified in `objc2-app-kit`
0.3.2 `src/generated/NSWorkspace.rs`: `activateFileViewerSelectingURLs(&self,
&NSArray<NSURL>)` (:107, returns nothing) and
`selectFile_inFileViewerRootedAtPath(&self, Option<&NSString>, &NSString) ->
bool` (:99); `objc2-foundation` 0.3.2 `NSURL::fileURLWithPath` (`NSURL.rs:1136`),
`NSArray::from_retained_slice` (`array.rs:61`).

### 3.2 `StorageScanDto` (Rust → UI)

SPEC-0009 fixes the envelope; SPEC-0012 owns `StorageDto` and allows additive
fields. This spec adds **one** field, `scan`, and one builder input; nothing is
renamed, removed or retyped. While `storage` is `null` (no disk sample yet,
normally < 1 s) the list waits with the rest of the section.

```rust
pub struct StorageDto { /* SPEC-0012's six fields */ pub scan: StorageScanDto }

#[serde(rename_all = "camelCase")]
pub struct StorageScanDto {
    pub running: bool,                    // a scan is in progress now
    pub last_attempt_unix: Option<u64>,   // end of the last scan, ok or failed
    pub failed: bool,                     // the last attempt produced no result
    pub result: Option<ScanResultDto>,    // last good result, kept while running or after a failure
}                                         // FDA state and blocked places: storage.access (SPEC-0019), not here
#[serde(rename_all = "camelCase")]
pub struct ScanResultDto {
    pub finished_at_unix: u64,            // ScanReport.scanned_at_unix
    pub categories: Vec<CategoryDto>,     // already filtered and sorted (below)
    pub hidden_count: u32,                // measured but under 1 MB, not listed
}
#[serde(rename_all = "camelCase")]
pub struct CategoryDto {
    pub id: CategoryIdDto,
    pub bytes: Option<u64>,               // None only for count-only categories
    pub count: Option<u32>,               // localSnapshots: number of snapshots
    pub complete: bool,                   // false: status Partial, or unreadable_dirs > 0
    pub revealable: bool,                 // ≥ 1 allow-listed path (§3.4)
}
#[serde(rename_all = "camelCase")]
pub enum CategoryIdDto { Trash, Downloads, AppCaches, DeviceBackups, Docker, Xcode,
                         NodeModules, PackageCaches, MailMessages, LocalSnapshots }
```

**Interface consumed from SPEC-0018/0019** (their names, used as is):
- SPEC-0018's `AppState.storage_scan: ScanState`: `report:
  Option<Arc<ScanReport>>` (last good report, with `scanned_at_unix` and per
  category a `CategoryResult` with `status` `Measured`/`Partial`/`Blocked`/
  `Skipped`, allocated `bytes`, `unreadable_dirs` and `paths:
  Vec<MeasuredPath>`, each with its own bytes; `local_snapshots` for the
  count-only row; absent categories are omitted), plus `running`,
  `last_attempt_unix` and `last_failed`. A `nodeModules` category exists only
  while SPEC-0019's `scanNodeModules` opt-in is on.
- SPEC-0018's `storage_scan::request_rescan(app, RescanWhy::User) ->
  RescanOutcome { Started, AlreadyRunning, TooSoon }`, which runs exactly the
  scan SPEC-0018 configures (same paths, opt-ins and QoS): the button never
  widens scope, so it can never cause a TCC prompt the scheduled scan would
  not. This spec owns the command around it (§3.5).
- SPEC-0019's `StorageDto.access: AccessDto` (FDA state `granted` /
  `denied` / `unknown`, `blockedCount`, places) is the only FDA and
  blocked-places contract; this spec reads `storage.access.fda` and
  `storage.access.blockedCount` and adds no field of its own for them.
  SPEC-0019's `privacy::gate` and `privacy::access_context` give the
  `AccessContext` (`fda`, `scan_downloads`, `downloads_denied`) for
  `revealable` and reveal.

**Builder rules** (`StorageScanDto::build`, pure, tested):
- Measured categories (status `Measured` or `Partial`) with bytes ≥ 1 000 000 (1 MB, decimal, like `formatDisk`)
  become rows; smaller ones only add to `hidden_count`. Count-only rows appear
  when `count ≥ 1`. Blocked, skipped, absent and not-opted-in categories are
  no rows. `complete` = status `Measured` and `unreadable_dirs == 0`.
- Order: bytes descending; ties by the enum order above; count-only rows last.
- `revealable` = the category is measured and has ≥ 1 path for which
  `privacy::gate(path, current AccessContext)` is `Open` (count-only: false);
  the context is `access_context` with `AccessState.fda` (no probe per
  publish).
  The gate is the same one `reveal_in_finder` applies (§3.4), so a button is
  hidden when access was lost since the (cached) scan, e.g. FDA revoked.
- No path, file name or project name crosses IPC (data minimisation; the UI
  needs none).
- Bytes are JSON numbers (< 2⁵³, exact in JS).

### 3.3 UI (`category-list.tsx`, `scan-status.tsx`)

Both read `usePanelStore((s) => s.snapshot?.storage?.scan ?? null)` and sit in
SPEC-0012's section below the real-free note, before Detalhes. Markup:

```text
<h3 id="storage-categories" tabIndex=-1>O que mais ocupa espaço</h3>
<ul id="storage-category-list" aria-labelledby="storage-categories">
  <li class="cat-row">
    <span class="cat-name">Downloads</span> <span class="cat-size tabular">30 GB</span>
    <p class="cat-about">Arquivos baixados da internet e de outros apps.</p>
    <button>Mostrar no Finder<span class="sr-only">: Downloads</span></button>
  </li> …
</ul>
<button aria-expanded={expanded} aria-controls="storage-category-list">Mostrar todas (7)</button>
<AccessRow access={storage.access} />         ← SPEC-0019's component, unchanged
<p class="scan-line"><time>Verificado há 3 h</time> · <button>Verificar de novo</button></p>
<p role="status" aria-live="polite" class="sr-only"></p>   ← always in the DOM
```

`scanPhase(scan, ack)` (pure) decides what shows; `ack` is the local result of
a rescan click (§3.5):

Rows are evaluated **in this order; the first match wins**: `running` >
`failedNoResult` > `readyAfterFailure` > `ready` > `never`. So `failed` with
`running` is `running`, and a result with `failed` (not running) is
`readyAfterFailure`. A `null` `lastAttemptUnix` counts as older than any ack.
Only an ack whose outcome is `started` or `alreadyRunning` is held (§3.5).

| Phase | Condition | List | Scan line |
| --- | --- | --- | --- |
| `running` | `running`, or a held `ack` and (`lastAttemptUnix` null or `< ack.startedAtUnix`) | previous result if any, else `storage.scan.running` | `storage.scan.running` only when the list shows a previous result (otherwise the list says it: one visible text, §8); no ` · `; button `aria-disabled`, kept in the DOM but visually hidden unless it has keyboard focus |
| `failedNoResult` | `failed`, no result | `storage.scan.failed` | button `storage.scan.retry` |
| `readyAfterFailure` | result and `failed` | rows + note `storage.scan.failedKeep` | as `ready` |
| `ready` | result | rows | `storage.scan.lastChecked` + `storage.scan.rescan` |
| `never` | anything else (no result, not running, not failed) | `storage.scan.never` | button `storage.scan.scanNow` |

- **Rows.** Line 1: name (`storage.category.<id>.name`) and size, right-aligned,
  `.tabular`. Size = `formatDisk(bytes)` (SPEC-0009, decimal, rounded down);
  `complete: false` → `storage.scan.atLeast` ("pelo menos 12 GB"); count-only →
  `storage.scan.copies` / `copiesOne`. Line 2: the about sentence
  (`text-secondary`, `--bb-muted`) followed by the reveal button (`Button`
  variant `link`, ≥ `--bb-hit`), which wraps below it when the line is full
  (`flex-wrap`). Rows with `revealable: false` have no button.
- **Accessible name** of each reveal button is "Mostrar no Finder: Downloads"
  (visible text first, so the spoken name contains the visible label, WCAG
  2.5.3); the category name is in an `sr-only` span.
- **Show all.** Collapsed shows the first 3 rows; `visibleRows(rows, expanded)`.
  The toggle appears only when there are > 3 rows: `storage.scan.showAll`
  ("Mostrar todas ({n})", n = all rows) / `storage.scan.showFewer`. The
  **toggle button** carries `aria-expanded={expanded}` and
  `aria-controls="storage-category-list"` (the `<ul>`'s id); the list itself
  carries neither. Plain local state, so it is
  collapsed again on every reopen (SPEC-0009's `viewEpoch` remount).
- **Empty result** (0 rows): `storage.scan.nothingBig`. If `hiddenCount` is 0
  and `storage.access.blockedCount` > 0, the `AccessRow` below explains why
  the list is empty.
- **`AccessRow`** is mounted as `<AccessRow access={storage.access} />`, in
  this slot only (SPEC-0019 §3.6 places it at the section end until this spec
  moves it); when and what it shows is SPEC-0019's.
- **Last checked**: `storage.scan.lastChecked` with SPEC-0010's
  `formatDuration(elapsed(result.finishedAtUnix, snapshot.atUnix))` (Rust's
  clock on both sides), in `<time dateTime="PT{s}S">`. It refreshes with each
  2 s snapshot. This line is **not** live (it would be read every minute).
- **Announcements**: the `sr-only` status line gets text only for a scan the
  user started: `storage.scan.running` on click, then `storage.scan.done` or
  `storage.scan.failed` when the phase leaves `running`. Rendered empty from
  the first render (SPEC-0012's VoiceOver note), cleared by the remount.
- **Running** shows no spinner and no progress (the scanner reports none);
  the text says it. `aria-busy="true"` on the `<ul>` while a previous result is
  shown during a scan.
- **Sizes and wrapping.** Text in `rem`; at Large and Muito grande the size
  never clips: the name wraps (it never truncates; names are short), the size
  stays on line 1. 360 pt width (UX §3).
- No `<a href>`; no colour carries meaning here (sizes are words and numbers).

### 3.4 `reveal_in_finder { category }` (allow-list)

```rust
#[tauri::command]
pub fn reveal_in_finder(app: AppHandle, state: State<'_, SharedAppState>,
                        category: CategoryIdDto) -> Result<(), RevealError>;
#[serde(rename_all = "camelCase")]
pub enum RevealError { NotScanned, Gone, NotOpened, MainThreadUnavailable }

pub struct MeasuredPath { pub path: PathBuf, pub bytes: u64 }   // from SPEC-0018
pub struct RevealPlan { pub open_folders: Vec<PathBuf>, pub select: Vec<PathBuf> }
pub enum PlanOutcome { Plan(RevealPlan), NotScanned, Gone }
pub fn reveal_plan(items: &[MeasuredPath], ctx: &AccessContext,   // SPEC-0019; ctx.home
                   exists: impl Fn(&Path) -> PathKind) -> PlanOutcome; // pure
```

- **Allow-list.** The argument is an enum: unknown strings fail to
  deserialise. The paths are the measured paths of that category in the
  **latest good scan result** in `AppState` (cloned under a brief lock). No
  result, or the category not measured there → `NotScanned`. Nothing else can
  ever be revealed; the command takes no path, URL or pattern.
- **Gate first, never touch a gated path.** The result may be cached from an
  earlier launch (FR-41), so "the scan already touched it" is not a basis: a
  fresh process doing `lstat` inside another app's container
  (`~/Library/Containers/com.docker.docker/…`) can raise macOS 14+'s "access
  data from other apps" prompt, and `~/Downloads` has its own prompt. So the
  command first builds the **current** `AccessContext` with
  `privacy::access_context`: FDA re-probed with `privacy::fda::probe(home,
  &RealOpener)` (opens and closes, reads no byte; a few µs), `scan_downloads`
  from settings, `downloads_denied` from `AccessState`. Without FDA, `gate`
  blocks the Trash, Mail, Messages, MobileSync and container paths (SPEC-0019
  §3.3), so they are never touched. Each
  cached path goes through `privacy::gate(path, &ctx)`; any result other than
  `Open` drops the path **without calling `exists`**. If the gate drops every
  path → `NotScanned` (the category is not measurable now).
- **Re-check** (`exists`, one `lstat` per gated-`Open` path): keep a path only
  if it still exists, is **not a symlink**, and lies under `ctx.home`
  (`Path::starts_with`, defence in depth). Nothing left → `Gone`.
- **Plan** (pure, tests): items largest first; a directory whose own name
  starts with `.` (`~/.Trash`, `~/.npm`) goes to `open_folders` (Finder does
  not show hidden items when selecting them in the parent); everything else
  goes to `select`. At most **3 Finder windows**: items are taken until three
  distinct windows (one per open folder, one per distinct parent of selected
  items) are used; the rest are dropped (a `node_modules` category with 40
  projects reveals the 3 largest).
- **AppKit** on the main thread through SPEC-0012's helper
  (`system_links::on_main_sync`, 2 s timeout → `MainThreadUnavailable`):
  `activateFileViewerSelectingURLs` with `fileURLWithPath` URLs for `select`,
  then `selectFile_inFileViewerRootedAtPath(None, folder)` for each open folder
  (`false` → `NotOpened`). Neither call opens a file with an app, runs code or
  changes a file.
- **After success** `panel::hide(&app, HideReason::Handoff)` (SPEC-0012: no
  `NSApp.hide`, no click guard), so Finder comes forward.
- **Logs**: `info!("reveal: {category:?} {n} path(s), {w} window(s)")`,
  `error!("reveal: {category:?} failed ({err:?})")`. Never a path (paths hold
  user and project names).
- **UI**: each row's button uses SPEC-0012's `useOpenTarget(() =>
  revealInFinder(id))` (1 s guard). On rejection, SPEC-0012's section status
  line gets `storage.scan.revealFailed` with `{category}` = the row's name (one
  failure text for every error: "Verifique de novo" covers `Gone`).
- **Fixture mode** (`BREATHBAR_PANEL_FIXTURE`): `AppState` holds no scan
  result, so `reveal_in_finder` always returns `NotScanned` and never calls
  AppKit; the fixture can never drive a real Finder action. `rescan_storage`
  is a no-op there (returns `tooSoon`, nothing is sent to the scanner).

### 3.5 `rescan_storage`

This spec defines and registers the command (handler in
`storage_actions/mod.rs`, `build.rs` manifest, `capabilities/main.json`).
It calls SPEC-0018's `storage_scan::request_rescan(&app, RescanWhy::User)`
(lock logic and `RescanOutcome` are SPEC-0018's) and wraps the outcome with
Rust's clock:

```rust
#[tauri::command]
pub fn rescan_storage(app: AppHandle) -> RescanAck;   // never fails
#[serde(rename_all = "camelCase")]
pub struct RescanAck { pub started_at_unix: u64, pub outcome: RescanOutcome } // started|alreadyRunning|tooSoon
```

- `started_at_unix` is Rust's wall clock, read right before
  `request_rescan` (whose decision takes one brief lock), comparable with
  `lastAttemptUnix`. The panel stays
  open. `ipc.ts`'s `rescanStorage()` returns `Promise<RescanAck>`.
- **`started` / `alreadyRunning`**: the component holds the ack in local
  state; `scanPhase` shows `running` until a snapshot has `lastAttemptUnix ≥
  startedAtUnix` and `running: false` (covers the ≤ 2 s before the next
  `health:update` and a scan that ends before it). **Safety drop:** if ~10 s
  after the ack a snapshot shows `running: false` and no newer attempt, the
  ack is dropped and the phase falls back to the snapshot's own phase (no
  silent stuck "running", FR-42). A remount drops the ack; the scan itself
  continues in Rust.
- **`tooSoon`** (the last scan finished < 60 s ago): the ack is dropped at
  once, the phase stays `ready`, and the `sr-only` status line gets
  `storage.scan.done` (the result shown is already fresh; no new key).
- Clicks while `running` do nothing (`aria-disabled`, focus kept; the button
  is visually hidden while running unless keyboard-focused, §3.3); plus the 1 s
  guard of `useOpenTarget`'s pattern (here a local guard, the call is not an
  "open"). `info!("storage_scan: user request ({outcome:?})")`.

### 3.6 The verdict's storage suggestion

UX §3.1: the suggestion opens System Settings "until M5 delivers FR-40". With
this spec, when `storage.scan.result` has ≥ 1 row, the suggestion (same text,
`verdict.action.storage` "Ver o que ocupa o disco") instead calls the store's
new `focusStorage()`: it bumps `storageFocus: number` in `panel-store` (additive
field, SPEC-0009's store); `category-list` reacts by
`scrollIntoView({ block: "start", behavior })` (`"auto"` under
`prefers-reduced-motion`, else `"smooth"`) and focuses the `h3`. Without rows
it keeps SPEC-0010's `openSystemSettings("storage")`. The panel stays open.

### 3.7 Catalog keys (both locales)

| Key | pt-BR | en |
| --- | --- | --- |
| `storage.scan.heading` | O que mais ocupa espaço | What takes up the most space |
| `storage.scan.reveal` | Mostrar no Finder | Show in Finder |
| `storage.scan.showAll` / `showFewer` | Mostrar todas ({n}) / Mostrar menos | Show all ({n}) / Show fewer |
| `storage.scan.atLeast` | pelo menos {size} | at least {size} |
| `storage.scan.copies` / `copiesOne` | {n} cópias / 1 cópia | {n} copies / 1 copy |
| `storage.scan.lastChecked` | Verificado há {duration} | Checked {duration} ago |
| `storage.scan.rescan` / `scanNow` / `retry` | Verificar de novo / Verificar agora / Tentar de novo | Check again / Check now / Try again |
| `storage.scan.running` | Verificando as pastas… | Checking folders… |
| `storage.scan.done` | Pastas verificadas. | Folders checked. |
| `storage.scan.never` | Ainda não verifiquei as pastas. | I haven't checked the folders yet. |
| `storage.scan.failed` | Não consegui verificar as pastas. | Couldn't check the folders. |
| `storage.scan.failedKeep` | A última verificação falhou; estes são os números anteriores. | The last check failed; these are the previous numbers. |
| `storage.scan.nothingBig` | Nada grande nas pastas que verifiquei. | Nothing big in the folders I checked. |
| `storage.scan.revealFailed` | Não consegui mostrar {category} no Finder. Verifique de novo. | Couldn't show {category} in Finder. Check again. |

`storage.category.<id>.name` / `.about` (UX §6: everyday words, no alarm, no
promise of speed):

| id | pt-BR name · about | en name · about |
| --- | --- | --- |
| `trash` | Lixeira · Arquivos que você apagou. Só liberam espaço quando a Lixeira é esvaziada. | Trash · Files you deleted. They free space only when the Trash is emptied. |
| `downloads` | Downloads · Arquivos baixados da internet e de outros apps. | Downloads · Files downloaded from the internet and other apps. |
| `appCaches` | Arquivos temporários dos apps · Cópias que os apps refazem quando precisam. | Temporary app files · Copies apps rebuild when they need them. |
| `deviceBackups` | Backups de iPhone e iPad · Cópias dos seus aparelhos guardadas neste Mac. | iPhone and iPad backups · Copies of your devices kept on this Mac. |
| `docker` | Docker · Imagens e contêineres do Docker, guardados num único arquivo. | Docker · Docker images and containers, kept in one file. |
| `xcode` | Xcode · Arquivos de compilação, arquivos de apps e simuladores. | Xcode · Build files, app archives and simulators. |
| `nodeModules` | Pastas node_modules · Dependências de projetos JavaScript; o projeto baixa de novo se precisar. | node_modules folders · JavaScript project dependencies; a project downloads them again when needed. |
| `packageCaches` | Downloads de ferramentas · Pacotes guardados por npm, Cargo, Gradle e Homebrew. | Developer tool downloads · Packages kept by npm, Cargo, Gradle and Homebrew. |
| `mailMessages` | Anexos do Mail e do Mensagens · Arquivos recebidos em e-mails e mensagens. | Mail and Messages attachments · Files received in email and messages. |
| `localSnapshots` | Cópias locais do Time Machine · O macOS apaga essas cópias sozinho quando precisa de espaço. | Local Time Machine copies · macOS deletes these copies on its own when it needs space. |

`{size}` uses `formatDisk`, `{duration}` SPEC-0010's `formatDuration`, `{n}` ≥ 2
for the plural keys. The " · " separator is markup. The about texts are a
design check for the owner (AC-15).

### 3.8 Fixtures

Every fixture's `storage` gains `scan` (SPEC-0009's round-trip test covers
them). New: `snapshot-scan-never.json`, `snapshot-scan-running.json` (running,
previous result), `snapshot-scan-ready.json` (8 rows incl. one `complete:
false`, one count-only, one `revealable: false`; `hiddenCount` 2;
and `storage.access` with `fda: "denied"`, `scanned: true`, `blockedCount` 2),
`snapshot-scan-failed.json` (failed, no
result). Usable on screen with `BREATHBAR_PANEL_FIXTURE` and in the browser
preview (SPEC-0009 §3.4).

## 4. Acceptance criteria

Agent-checkable unless marked **owner**.

- [x] AC-1: `StorageScanDto::build` (Rust): rows only for measured ≥ 1 MB and
      count-only with ≥ 1; sub-1 MB → `hiddenCount`; blocked/absent/not opted
      in → no row; order bytes desc, ties by enum order, count-only last;
      `revealable` false for count-only and pathless; `complete: false` for a
      `Partial` category and for a `Measured` one with `unreadable_dirs ≥ 1`
      (e.g. an `EPERM` sub-folder of `Library/Caches`, moved here from
      SPEC-0019 AC-3), `true` otherwise; the DTO has no `fullDiskAccess` and no
      `blockedCount` key (those are `storage.access`); JSON keys exactly as §3.2 (camelCase, ids as camelCase strings); no
      string in the serialised DTO contains `/` (no path crosses IPC). Every
      fixture deserialises.
- [x] AC-2: `reveal_plan` (Rust, table): largest first; `.Trash`, `.npm` →
      `open_folders`; `DerivedData` + `Archives` (same parent) → one window;
      40 `node_modules` in 40 projects → 3 paths; a symlink, a missing path and
      a path outside `home` are dropped; nothing left after `exists` → `Gone`.
      **Gate before touch:** a cached result with Docker
      (`~/Library/Containers/com.docker.docker/…`), `~/Downloads` and
      `~/.Trash` paths, `fda: Denied`, `scan_downloads: false` → `NotScanned`
      and the mock `exists` records **zero** calls for those paths (the same
      input with `fda: Granted`, `scan_downloads: true` → calls and a plan).
      `StorageScanDto::build` with the same `fda: Denied` context gives those
      rows `revealable: false`.
- [x] AC-3: `reveal_in_finder` (Rust): `"trash"` deserialises; `"Trash"`,
      `"/Users/x"`, `"../x"`, `""` are rejected; no result → `NotScanned`;
      category absent from the result → `NotScanned`; errors serialise as
      `"notScanned"|"gone"|"notOpened"|"mainThreadUnavailable"`. The command
      signature has no `String`/`PathBuf` argument (grep). In fixture mode
      `reveal_in_finder` returns `NotScanned` and `rescan_storage` sends
      nothing to the scanner. `RescanAck` serialises as `{ "startedAtUnix":
      n, "outcome": "started"|"alreadyRunning"|"tooSoon" }`.
- [x] AC-4: ACL: `build.rs` manifest and `capabilities/main.json` list
      `reveal_in_finder` and `rescan_storage` (test reads both with
      `include_str!`); the settings window's capability does not; CSP and
      plugins unchanged (`git diff` of `tauri.conf.json`, `Cargo.toml`,
      `package.json` dependencies empty).
- [x] AC-5: `scanPhase` (Vitest, table): every row of §3.3's table, plus the
      overlaps: `failed` + `running` → `running`; result + `failed`, not
      running → `readyAfterFailure`; held ack + `lastAttemptUnix: null` →
      `running`; ack with `lastAttemptUnix` equal to `startedAtUnix` and
      `running: false` → not running; ack `tooSoon` + result → `ready`; held
      ack, `running: false`, no newer attempt for 10 s → the snapshot's own
      phase; `visibleRows` 3 when collapsed, all when expanded.
- [x] AC-6: Category list (Vitest, pt-BR and en, `snapshot-scan-ready.json`):
      heading text; 3 `<li>` collapsed, 8 expanded; toggle text "Mostrar todas
      (8)" / "Show all (8)"; the **toggle button** has `aria-expanded`
      `"false"`/`"true"` and `aria-controls="storage-category-list"`, and the
      `<ul>` has that id; sizes via `formatDisk` ("30 GB");
      incomplete row "pelo menos 12 GB" / "at least 12 GB"; count-only "3
      cópias" / "3 copies" and no button; `revealable: false` → no button; each
      button's accessible name is "Mostrar no Finder: {name}"; collapsed again
      after the `viewEpoch` remount; `nothingBig` for 0 rows; no `a[href]`.
- [x] AC-7: Scan line (Vitest, mocked `invoke`, fake timers): "Verificado há
      3 h" / "Checked 3 h ago" for `atUnix − finishedAtUnix` = 10 800; one
      `invoke("rescan_storage")` per click, none while running or within 1 s;
      after the ack the button is `aria-disabled` until a snapshot with
      `lastAttemptUnix ≥ startedAtUnix` and `running: false`; an ack with
      outcome `tooSoon` never disables the button and keeps the rows and
      "Verificado há …"; the status
      region is empty on first render, then "Verificando as pastas…", then
      "Pastas verificadas." (or the failure text); never/failed phases show
      their texts; `failedKeep` shows with rows.
- [x] AC-8: Reveal button (Vitest): one `invoke("reveal_in_finder", {
      category: "downloads" })` per click (also for a double click within 1 s);
      a rejection logs `console.error` and puts "Não consegui mostrar Downloads
      no Finder. Verifique de novo." in SPEC-0012's status line.
- [x] AC-9: Suggestion (Vitest): with rows, the verdict's storage suggestion
      calls no command, bumps `storageFocus`, and focus lands on the `h3`;
      without rows it invokes `open_system_settings { pane: "storage" }` as in
      SPEC-0010.
- [x] AC-10: Catalog: every §3.7 key in both locales with those exact texts
      (parity test + Vitest table); SPEC-0012's `storage.*` keys unchanged.
- [x] AC-11: SPEC-0012 not broken: its AC-1 to AC-11 tests pass unchanged
      except for the added `scan` field in fixtures and builders.
- **Prompt rule for every on-screen check (AC-12 to AC-14):** the agent never
  grants, answers or resets a TCC/privacy permission. **Screenshot rule:** the
  agent captures the screen only through a screen tool that is already
  granted; it never makes a new Screen Recording or other TCC grant. If no
  such tool is available, the screenshot steps of that AC move to the owner
  checklist (the agent still runs the non-visual parts: logs, `lsappinfo`,
  `du`). If any TCC or privacy
  prompt appears, the agent takes a screenshot, leaves the prompt unanswered,
  records the AC as **failed** with the screenshot, and stops that check.
- [ ] AC-12a: On screen (agent, SPEC-0024-signed debug bundle, **no FDA**,
      `scanDownloads` off, real scan): the three largest measured `open`
      categories (e.g. `xcode`, `appCaches`, `packageCaches`) each reveal:
      Finder comes forward (`lsappinfo front`), the expected folder is in the
      screenshot (screenshot rule: else owner), the panel hides, and `reveal:` is logged with no path.
      Trash, Downloads, Docker and Mail are not listed as revealable rows (they
      are blocked: counted in `AccessRow`, no reveal button). Verificar de
      novo shows "Verificando as pastas…", then a new "Verificado há menos de
      1 min". No prompt: screenshots during reveal and rescan, and SPEC-0019
      AC-13's `log show --last 10m --predicate 'subsystem == "com.apple.TCC"'`
      has no request for the bundle id.
- [ ] AC-12b (**owner**, owner checklist, "waiting for the owner" until done):
      after the owner grants Full Disk Access to the SPEC-0024-signed build and
      turns on Downloads (SPEC-0019 §3.7): Show in Finder on Trash opens the
      Trash window, on Downloads selects it in the home folder. Then **quit
      and relaunch** (cached result), revoke FDA in System Settings, open the
      panel: Trash/Docker/Mail rows have no reveal button, and a reveal of any
      remaining row raises no prompt.
- [ ] AC-13a: Accuracy (agent, M5 exit criterion, no FDA): for the two
      largest `open` categories with `complete: true` (rows with `complete:
      false` are excluded), the DTO's exact `bytes` (from SPEC-0018's
      per-category `debug` log line or `get_snapshot`) vs D = `du -skx` × 1024
      over the same roots (allocated, same device, carve-outs subtracted), run
      right after the scan: |bytes − D| ≤ 1 % of D. `du` runs only on those
      `open` roots (never on `~/.Trash`, `~/Downloads`, `~/Library/Mail` or
      Containers, which would need a grant for the agent's terminal). Plus
      Finder: Get Info on the same folders, "on disk" size within one display
      step of the panel text (agent screenshot under the screenshot rule, else
      owner).
- [ ] AC-13b (**owner**, owner checklist, "waiting for the owner" until done):
      with FDA and Downloads granted (AC-12b), the same `bytes` vs `du -skx`
      (±1 %) and Finder Get Info (one display step) comparison for Downloads
      and Trash.
- [ ] AC-14: Keyboard and size (agent under the screenshot rule, else owner; fixture `snapshot-scan-ready.json`;
      focus and activation only: in fixture mode a reveal returns
      `notScanned`, so the reveal-failed status text is the accepted result):
      Tab order heading-area buttons → reveal buttons → show all →
      `AccessRow` disclosure → Verificar de novo → Detalhes; visible focus; Enter/Space
      activate; Esc closes. At Large and Muito grande nothing clips or
      overlaps. (Since SPEC-0025, 2026-12-21, the order is app rows → reveal
      icon buttons → `AccessRow` → Verificar de novo → footer; dropped: show
      all, Detalhes and "reveal buttons wrap below the about text".)
- [ ] AC-15 (**owner**): VoiceOver reads the list as a list with its count,
      each row's name, size and "Mostrar no Finder: {name}", and announces
      "Verificando as pastas…" / "Pastas verificadas.". (Dropped 2026-12-21,
      SPEC-0025: the about texts, the expanded state and the 3-row default; the
      list is the 5 largest categories plus "Outros".)
- [x] AC-16: Files under 400 lines; `bun run typecheck`, `bun run test`,
      `cargo clippy -D warnings`, `cargo test` pass.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `panel_dto::storage_scan::tests` | yes |
| AC-2, AC-3 | `storage_actions::reveal_plan::tests`, `storage_actions::tests` + grep | yes |
| AC-4 | `storage_actions::tests::acl_lists_commands`; `git diff` | partly |
| AC-5–AC-9 | `src/lib/storage-scan.test.ts`, `category-list.test.tsx`, `scan-status.test.tsx`, verdict tests | yes |
| AC-10, AC-11 | locale parity, SPEC-0012's suites | yes |
| AC-12a, AC-13a, AC-14 | agent on a signed `bun tauri build --debug` bundle (SPEC-0024 identity, no FDA), TCC log, `du`; screenshots and Finder Get Info only through an already-granted screen tool, else owner (§4 screenshot rule) | no |
| AC-12b, AC-13b, AC-15 | owner checklist ("waiting for the owner" until the owner grants FDA/Downloads and checks) | no |
| AC-16 | `wc -l`, CI | yes |

## 6. Risks and open questions

- **Contract changes** (binding once approved):
  1. `StorageDto.scan: StorageScanDto` (additive inside SPEC-0012's sub-DTO;
     SPEC-0009's envelope untouched); `StorageDto::build` gains the scan input.
     **SPEC-0009 change:** `panel_dto::build` gains the scan input (result
     `Arc`, scan flags, `AccessContext`), read by its two call sites
     (`TrayPublisher::publish`, `get_snapshot`) under the `AppState` lock they
     already take. If SPEC-0018 already threads this input, this spec reuses
     it and adds only the `AccessContext`.
  2. New command `reveal_in_finder { category }`, panel window only. The
     overview's planned `reveal_in_finder { path }` is **replaced**: no path
     from the WebView. New command `rescan_storage` (panel window only),
     defined here around SPEC-0018's `request_rescan`, returning `RescanAck {
     startedAtUnix, outcome: RescanOutcome }`.
  3. `system_links` main-thread helper becomes `pub(crate) on_main_sync`;
     `HideReason::Handoff` reused for Finder.
  4. SPEC-0010's storage suggestion leads to the list when it has rows;
     `panel-store` gains `storageFocus` + `focusStorage()`.
  5. SPEC-0012's section status line also carries reveal failures (last
     failure wins).
  6. From SPEC-0018/0019: the interface in §3.2 (`ScanState` with
     `Arc<ScanReport>`, per-path bytes, `running`/`last_attempt_unix`/
     `last_failed`, `request_rescan`; `storage.access` and
     `<AccessRow access={…} />`). Category ids map 1:1 to `CategoryIdDto`.
- **Finder and hidden items.** Selecting a hidden item may show its parent
  without it; hence `open_folders` for dot-named folders. Behaviour of
  `selectFile(nil, root)` on `~/.Trash` (Finder's Trash window or a plain
  folder) is checked in AC-12b (owner); if it misbehaves, Trash falls back to
  `select` of `~/.Trash`.
- `activateFileViewerSelectingURLs` returns nothing: success means "asked".
- **Reveal and TCC (decided).** Not tested on this Mac whether an `lstat` in a
  fresh process on a path inside another app's `~/Library/Containers` raises
  the App Data prompt: such a test would touch the owner's TCC state. The
  spec avoids the question by gating before any touch (§3.4), with the same
  `privacy::gate` the scanner uses; the relaunch-with-cached-result case is
  owner check AC-12b. Since SPEC-0019's `gate` blocks FDA-only places and
  containers without FDA, reveal of Trash/Mail/Docker is only possible with
  FDA (Downloads with its opt-in), and is verified by the owner.
- **TCC grants are owner actions.** The agent never grants FDA or Downloads,
  never answers a prompt and never runs `du` on gated folders; those parts of
  AC-12/AC-13 are owner checks (AC-12b, AC-13b).
- **Window cap 3** is a judgement (several parents per category); owner may
  prefer 1.
- About texts must stay true for SPEC-0018's final paths. Time Machine shows
  a count, no size, no reveal. No cleanup buttons on purpose (FR-34).

**Docs to update** (implementation PR): overview IPC table and layout; UX
§3.4 and §3.1; SPEC-0010/0012 changes tables; storage scanning "Actions";
owner checklist (AC-12b, AC-13b, AC-15, window cap); roadmap M5.

## 7. Verification

Run on 2026-12-20 in the implementation worktree (macOS 27, Apple silicon).
The spec's `cargo test --locked panel_dto storage_actions` is not valid cargo
syntax (one filter only); the whole suite was run instead.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | Pass | `panel_dto::storage_scan::tests` (7 tests): filter (≥ 1 MB, exactly 1 MB is a row, `hiddenCount`), blocked/skipped/absent/not-opted-in → no row, order (bytes desc, `appCaches`/`xcode` tie by enum order, `localSnapshots` last), `complete` false for `Partial` and for `Measured` + `unreadable_dirs = 1` (the `EPERM` Caches case), `revealable` false for count-only/pathless/no context, JSON keys exact, no `fullDiskAccess`/`blockedCount`, no string with `/`, id words; `fixtures_round_trip` covers the 4 new fixtures (12 in Rust's list) |
| AC-2 | Pass | `storage_actions::reveal_plan::tests` (9): largest first, `.npm`/`.Trash` opened, `DerivedData` + `Archives` one window, 40 projects → 3 paths, symlink/missing/outside-home dropped (outside home never `lstat`ed), `Gone`; **gate before touch**: Docker container, `Downloads`, `.Trash` with `fda: Denied`, `scan_downloads: false` → `NotScanned` and **0** recorded `exists` calls; with `Granted` + opt-in → 3 calls and a plan. `gated_rows_are_not_revealable_without_access` (AC-1 suite) gives the same rows `revealable: false` |
| AC-3 | Pass | `storage_actions::tests`: `"trash"` accepted; `"Trash"`, `"/Users/x"`, `"../x"`, `""`, `1`, `null` rejected; no result / absent / blocked / `localSnapshots` / no context → `NotScanned` with an `exists` that panics if called; fixture mode → `NotScanned`; `rescan_outcome(fixture)` → `tooSoon` and the request closure never runs; error words; `RescanAck` JSON. Grep test `reveal_signature_has_no_path_argument` (no `String`/`PathBuf`/`&str`/`Path` in the signature) |
| AC-4 | Pass | `storage_actions::tests::acl_lists_commands` (build.rs + `main.json` list both; `settings.json` and `onboarding.json` do not); Vitest `capabilities.test.ts` (every manifest command granted). `git diff origin/main -- src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock package.json bun.lock` is empty |
| AC-5 | Pass | `src/lib/storage-scan.test.ts`: every §3.3 row, the overlaps, held ack + `null`, equal `lastAttemptUnix` → not running, `tooSoon` + result → `ready`, the 10 s drop (9 999 ms still running, 10 000 ms the snapshot's own phase, kept while Rust says running), `visibleRows` |
| AC-6 | Pass | `category-list.test.tsx` (pt-BR and en on `snapshot-scan-ready.json`): heading, 3 → 8 `<li>`, toggle text, `aria-expanded`/`aria-controls` on the toggle only, `id` on the `<ul>`, "30 GB", "pelo menos 12 GB"/"at least 12 GB", "3 cópias"/"3 copies" without a button, `revealable: false` rows without a button, accessible name "Mostrar no Finder: Downloads" starting with the visible label, collapsed after the remount, `nothingBig`, no `a[href]` |
| AC-7 | Pass | `scan-status.test.tsx` (11 tests, mocked `invoke`, fake timers where timing matters): "Verificado há 3 h"/"Checked 3 h ago" with `datetime="PT10800S"`; one `rescan_storage` per click, none while running or within 1 s; `aria-disabled` until a snapshot with `lastAttemptUnix ≥ startedAtUnix` and `running: false`; `tooSoon` never disables and keeps rows and time; status empty → "Verificando as pastas…" → "Pastas verificadas." or the failure text; `failedKeep` with rows; never/failed texts; the 10 s drop; remount clears |
| AC-8 | Pass | `category-list.test.tsx`: one `reveal_in_finder { category: "downloads" }` per double click, a second after 1 s; a rejection logs and puts "Não consegui mostrar Downloads no Finder. Verifique de novo." in the section's status line |
| AC-9 | Pass | `category-list.test.tsx`: with rows the suggestion calls no command, `storageFocus` 0 → 1, `scrollIntoView({ block: "start", behavior: "smooth" })`, focus on the `h3`; without rows `open_system_settings { pane: "storage" }`. SPEC-0010's own suggestion tests pass unchanged |
| AC-10 | Pass | `storage-scan.test.ts` catalog table (18 `storage.scan.*` keys and 10 × name/about, both locales, exact texts) and the locale parity tests; SPEC-0012's `storage.*` table unchanged and green |
| AC-11 | Pass, with two test edits | SPEC-0012's suites pass. Besides the added `scan` field in the `storage()` helpers, two expectations changed because this spec moves things: the manage-button test reads SPEC-0012's status line by `:scope > .storage-status` (the section now also holds the scan line's always-present `sr-only` status, §3.3), and SPEC-0019's "sits at the end" test now asserts the §3.3 slot (after the list, before the scan line and Detalhes) |
| AC-12a | **Owner** | Needs a real scan of the real home on a SPEC-0024-signed build and clicks in the panel; this run's rules forbid scanning the real home and the agent has no granted screen tool. Steps in the owner checklist (SPEC-0020 section) |
| AC-12b | Owner | Owner checklist |
| AC-13a | **Owner** | Same reason as AC-12a (the DTO bytes come from a real-home scan); the owner checklist has the `du -skx` commands, on `open` roots only |
| AC-13b | Owner | Owner checklist |
| AC-14 | Partly (agent: sizes); keyboard owner | Vite preview with mocked IPC at 360 pt (`?fixture=snapshot-scan-ready&lang=pt-BR`, Normal and `text=xlarge`): nothing clips, the size stays on line 1 ("pelo menos 12 GB"), long names wrap, at Muito grande the reveal buttons wrap below the about text. Tab order, visible focus, Enter/Space and Esc in the real panel need screen control: owner checklist |
| AC-15 | Owner | Owner checklist (VoiceOver, about texts, 3-row default, window cap 3) |
| AC-16 | Pass | Every new or changed source file < 400 lines (largest: `ipc.ts` 304, `panel_feed.rs` 301); the locale catalogs are data files at 432 lines (§8). `bun run typecheck`, `bun run test` (51 files, 800 tests), `bun run build`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (515 passed, 16 ignored), `bun tauri build --debug` all clean |

## 8. Implementation log

- **Done:** `panel_dto/storage_scan.rs` (`CategoryIdDto` with `scan_id()`,
  `StorageScanDto::build` over a `ScanInput { scan: &ScanState, ctx:
  Option<&AccessContext> }`); `StorageDto.scan`; `panel_dto::build` gains the
  scan input; `panel_feed::scan_context` builds the context with SPEC-0019's
  `access_context` on `access.scan_home` with the stored FDA value, the fake,
  `downloads_denied` and the `scanDownloads` setting (no probe per publish).
  The publisher already receives a full `AppState` clone; `get_snapshot` and
  `bump_seq` clone `storage_scan` in the lock they already take.
  `storage_actions/{mod,reveal_plan}.rs` with `reveal_in_finder`,
  `rescan_storage`, `plan_for`, `rescan_outcome`, `lstat_kind`; registered in
  `lib.rs`, `build.rs`, `capabilities/main.json`. Frontend: `ipc.ts` types and
  wrappers, `storage-scan.ts`, `CategoryList`, `ScanStatus` + `useRescan`, a
  `ScanArea` in `storage-section.tsx` (list → `AccessRow` → scan line, before
  Detalhes), `panel-store.storageFocus`/`focusStorage()`, the verdict
  suggestion, `storage.css` rows, 4 new fixtures and `scan` in the 14 others,
  18 + 20 strings per locale; the dev preview answers `rescan_storage` with
  `tooSoon`, like Rust's fixture mode.
- **Decisions inside the spec:**
  - `system_links::on_main_sync` was already `pub` (SPEC-0016 shared it), so
    the "make it `pub(crate)`" step needed no change.
  - Window cap: an item that would need a 4th window is skipped; later items
    that share an already-used window are still taken (the spec's "taken
    until three windows" read as a cap, not a stop). With 40 projects this
    gives the 3 largest, as AC-2 requires.
  - Count-only rows are `complete: true` (nothing was unreadable).
  - Paths are deduplicated before `lstat` (the `*DeviceSupport` glob can
    repeat one).
  - The ack and the phase live in `useRescan`, called once by the section's
    `ScanArea`, so the list ("running" without a result, `aria-busy`) and the
    scan line share one phase; both components get the store's scan through
    that parent.
  - The section's status line keeps "last failure wins" with a `lastFailure`
    state (`"manage"` or a category id); the manage button's failure still
    clears on its own later success.
  - `.cat-size` carries `data-user-data`: SPEC-0009's "no hard-coded text"
    test rejects "30 GB" (`formatDisk`'s units are the same in both locales),
    as it already exempts user paths.
  - While `running` the button keeps the label it would have
    (`rescan`/`scanNow`), with `aria-disabled`.
- **Problems → solutions:**
  - SPEC-0012's manage test found two `role="status"` in the section → it
    selects SPEC-0012's own line (`:scope > .storage-status`); AC-11 note.
  - A scan that ends before the ack arrives would never be announced (the
    phase never shows `running`) → the announcement follows a small
    `idle → requested → held` step: when a held ack is dropped and the phase
    is not running, "Pastas verificadas." (or the failure) is announced.
    Regression test "a scan that ends before the ack arrives".
  - `reveal` borrowed a temporary `State` across the lock (E0716) → bound to a
    local first.
  - The dev preview's `mockIPC` answered `rescan_storage` with `null` → it
    answers `{ startedAtUnix, outcome: "tooSoon" }`.
  - SPEC-0009's AC-13 text walker failed on the sizes → `data-user-data` (above).
- **Deviations:** the locale catalogs grow to 432 lines each (single JSON
  files read whole by Rust and TS; splitting them is out of scope).
  AC-12a, AC-13a and AC-14's keyboard part moved to the owner (no real-home
  scan and no granted screen tool in this run).
- **Follow-ups:** `panel_feed::scan_context` calls `access_context`, which
  logs one `warn!` per call when the debug-only `BREATHBAR_FAKE_FDA=granted`
  is set without a fixture home: with the panel open that is one line per
  2 s, in that debug misconfiguration only. The owner may prefer a window
  cap of 1 (AC-15).
- **Code review fixes (2026-12-20):** the category `<ul>` now carries an
  explicit `role="list"`. `.cat-list` uses `list-style: none`, and WebKit
  (the panel's WKWebView) drops list semantics for such lists, so VoiceOver
  would not announce "list, N items" (AC-15). jsdom always reports a `ul` as a
  list, so the regression test in `category-list.test.tsx` asserts the
  attribute itself.
- **Rebase on main (2026-12-20):** rebased after SPEC-0021 (#33) and
  SPEC-0023 (#34). Conflicts only in `CHANGELOG.md`, `docs/devlog/README.md`
  and `docs/specs/README.md`, resolved keeping both sides (newest on top;
  SPEC-0021 keeps main's "In progress (owner step pending)"). No code
  conflict; all local checks re-run green (Vitest 800, cargo 515 + 16
  ignored).
- **Owner's Mac check fix (2026-12-20):** during the first scan on the
  signed release build (no result yet) the section showed "Checking
  folders…" twice: as the list's note and again in the scan line, as
  "Checking folders… · Check now".
  - Cause: §3.3's `running` row gave both columns `storage.scan.running`;
    with no previous result the list has nothing else to show, so both
    texts rendered. The scan line also kept the disabled button visible.
    It was `aria-disabled` and muted, the same colour as the text around
    it, so "· Check now" read as an action that a click would ignore.
  - Which one the spec intends: in the other no-result phases (`never`,
    `failedNoResult`) the list's note carries the state and the scan line
    only the action; with a result the list shows rows and the scan line is
    the only place that can say a scan is running. So: no result → the list
    says "Checking folders…" and the scan line shows no lead text; with a
    result → the rows (`aria-busy`) and the scan line's "Checking folders…".
    Exactly one visible text in both cases. The `sr-only` status still
    announces it once, for a scan the user started (unchanged).
  - The button: §3.5 wants it `aria-disabled` with focus kept (a keyboard
    user who pressed it must not lose focus), so it is not removed. While
    running it stays in the DOM and tab order but is visually hidden
    (`.scan-button[aria-disabled="true"]:not(:focus-visible)`, the
    `sr-only` pattern) and the ` · ` separator is dropped. With keyboard
    focus it shows, muted, with its focus ring. VoiceOver still reads it as
    dimmed.
  - Regression tests (`scan-status.test.tsx`, pt-BR and en): `first scan,
    no result: the list says it, the line offers nothing` (one visible
    "Verificando as pastas…"/"Checking folders…", it is the list's
    `.cat-note`, one `role="status"` with it, no `·`, no lead, button still
    `aria-disabled`); `with a previous result: rows in the list, the line
    says it`; `the disabled button is hidden only without keyboard focus`
    (storage.css rule). The new tests failed on the old `scan-status.tsx`.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M5 planning. Decisions: scan state inside SPEC-0012's `StorageDto` (no envelope change); reveal by category id with Rust's allow-list from the latest good scan, `lstat` re-check, no symlinks, under `~`, ≤ 3 Finder windows, dot-folders opened instead of selected; `rescan_storage` only triggers SPEC-0018's configured scan; rows ≥ 1 MB, top 3 then "show all"; "last checked" from Rust clocks; verdict suggestion leads to the list; no deletions (FR-34) |
| 2026-12-20 | Revised after independent review | (1) AC-12/AC-13 split into agent parts on a no-FDA signed build (open categories only, `du` only on open roots, TCC log + screenshots) and owner parts (Trash, Downloads after FDA and the Downloads opt-in; relaunch with cached result and FDA revoked), plus an explicit rule: the agent screenshots any TCC prompt, never answers it, records a failure. (2) Reveal gates every cached path with SPEC-0019's `privacy::gate` on a current `AccessContext` (FDA re-probed) before any `lstat`; `revealable` uses the same gate; Rust test proves zero `exists` calls for gated paths; the fresh-process App Data prompt question is avoided by design and left to the owner check rather than tested on the owner's TCC state. (3) Accuracy compares the DTO's exact `bytes` with `du -skx` (±1 %), excludes `complete:false`, adds Finder Get Info (exit criterion). (4) `rescan_storage` is SPEC-0018's command, now returning `RescanAck { startedAtUnix, outcome }`; `tooSoon` never holds `running`; ack dropped after ~10 s with no new attempt. (5) `scanPhase` precedence running > failedNoResult > readyAfterFailure > ready > never; null `lastAttemptUnix` older than any ack; overlaps in AC-5. (6) `panel_dto::build` and its two call sites listed as a SPEC-0009 change; fixture-mode reveal returns `notScanned`, rescan is a no-op, AC-14 checks focus/activation only. (7) Toggle button carries `aria-expanded` and `aria-controls="storage-category-list"` | Independent review findings (TCC owner preconditions, cached-result reveal prompt risk, NFR-3/Finder coverage, stuck running state, ambiguous phases, missing contract change, misplaced ARIA) |
| 2026-12-20 | Cross-spec consistency pass (M5/M6) | FDA contract is SPEC-0019's: `StorageScanDto.full_disk_access`/`FdaDto`/`"missing"` and `ScanResultDto.blocked_count` removed, UI reads `storage.access.fda`/`blockedCount`, `FdaCard` → `<AccessRow access={storage.access} />` (header, §1 sketch, §2, §3.1–§3.3, §3.8 fixtures `access.fda: "denied"`, AC-1, AC-12a, AC-14, §6); `rescan_storage` defined and registered here around SPEC-0018's `request_rescan(User)`, "SPEC-0018 change" item dropped (§2, §3.1, §3.5, §6); SPEC-0018 names used (`ScanState`, `ScanReport`, `scanned_at_unix` → `finishedAtUnix`, `complete` = `Measured` and `unreadable_dirs == 0`), the "if SPEC-0019 already…" hedge removed; reveal uses `privacy::fda::probe` + `access_context`; `gate` now blocks FDA-only places without FDA, so AC-2/AC-12b stand; `complete: false` from an `EPERM` Caches sub-folder asserted in AC-1 (moved from SPEC-0019 AC-3); `nodeModules` row depends on SPEC-0019's `scanNodeModules`; screenshot rule: agent only via an already-granted screen tool, else owner (AC-12a, AC-13a, AC-14, §5) | Verified cross-spec findings (duplicate FDA contract, rescan command owner, gate vs revealable, screenshot rule) |
| 2026-12-20 | Implemented; status In progress (owner checks pending) | AC-1 to AC-11 and AC-16 pass, AC-14 sizes checked in the dev preview (§7); AC-12a, AC-13a and the keyboard part of AC-14 moved to the owner (no real-home scan and no granted screen tool in this run); decisions and deviations in §8 |
| 2026-12-20 | Code review fixes | Category `<ul>` gets explicit `role="list"` so WebKit/VoiceOver keeps list semantics despite `list-style: none` (AC-15); regression test asserts the attribute | Confirmed code review finding (VoiceOver would not read the list with its count) |
| 2026-12-20 | Owner Mac check: "Checking folders…" shown twice | §3.3 `running` row: the scan line says it only when the list shows a previous result; the disabled button is visually hidden while running unless keyboard-focused (still `aria-disabled`, focus kept), no ` · `. Regression tests in both locales (§8) |
| 2026-12-24 | AC-14 and AC-15 follow the list of SPEC-0025 (5 largest categories, "Outros", icon buttons); the parts on the category sentences, "Mostrar todas" and Detalhes are dropped, not passed. AC-5 (its `visibleRows` part), AC-6, AC-9 and AC-10 stay ticked as history: they passed on 2026-12-20, partly on UI and texts that SPEC-0025 removed | SPEC-0025 §3.2 (owner decision, 2026-12-21). Post-release audit: checks must match the UI that ships |
