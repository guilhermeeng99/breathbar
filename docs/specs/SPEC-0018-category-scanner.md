# SPEC-0018: Category scanner

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending) |
| Milestone | M5 |
| Requirements | FR-40, FR-41; data for FR-17, FR-33 and FR-42 (their UI is SPEC-0019/0020); NFR-1, NFR-2, NFR-3, NFR-4, NFR-10, NFR-11 |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md) |
| Depends on | SPEC-0004 (`AppState`, `Sample.low_power`, `Sample.thermal`, thread/QoS pattern), SPEC-0008 (`app_data_dir`, move-aside helper), SPEC-0013 (`atomic_file::write_atomic`, settings file), SPEC-0019 (**contract owner** of the `privacy` module: `FdaState`, `privacy::fda::probe`, `gate`, `classify_root_errno`, `access_context`, `AccessContext`, `AccessState`, `BlockedPlace`, `refresh(BeforeScan)`, `BREATHBAR_FAKE_FDA`; §3.6; and of the `scanNodeModules` setting, §3.5), SPEC-0024 (signed build for AC-13). **Consumed by** SPEC-0019 (`AccessState.blocked`, `request_rescan(AccessChanged)` on an access change and from its settings hooks) and SPEC-0020 (`ScanState`/`ScanReport`, measured paths, `request_rescan(User)`; it owns `StorageScanDto`, its builder, the `rescan_storage` command and fixtures). **Merge order:** SPEC-0018 → SPEC-0019 → SPEC-0020; SPEC-0019 must be approved before this spec's implementation starts (§3.6) |
| Branch / PR | `spec/0018-category-scanner` / #27 |
| Created / Done | 2026-12-20 / — (implemented 2026-12-20; AC-13 and the AC-14 Finder check are owner checks) |

## 1. Summary

A background thread that, once a day and on request, measures how much disk
the known heavy places use (caches, Xcode, package caches, Docker, Downloads,
Trash, iPhone backups, Mail, optional `node_modules`) and counts local Time
Machine snapshots. It reads only directory metadata with `getattrlistbulk(2)`
at `QOS_CLASS_BACKGROUND`, never follows symlinks, never enters a mount point
or another volume, counts hard links once and keeps within a CPU and wall
budget. Before touching any path it asks SPEC-0019's `privacy::gate`, so it
never causes a privacy prompt the user did not opt into; places it cannot see
are reported as `blocked` (category status plus SPEC-0019's `BlockedPlace`
list), never hidden. Results go into `AppState` and a path-free cache file
with a timestamp. This spec has no UI and no IPC command: SPEC-0020 draws the
rows and owns `rescan_storage`, SPEC-0019 the Full Disk Access flow.

## 2. Scope

**In scope**
- `src-tauri/src/storage_scan/` (§3.1): catalog, buffer parser, walker,
  aggregation, `node_modules` search, Time Machine count, cadence, cache,
  thread, `request_rescan`.
- `AppState.storage_scan: ScanState` and the scanner-side data SPEC-0020
  reads (§3.11); writing `AccessState.blocked` / `downloads_denied` (§3.6).
- Because this spec merges first: the code of `privacy/gate.rs` and
  `privacy/fda.rs` and a minimal `AccessState` **exactly as SPEC-0019 §3.3–§3.4
  define them** (§3.6). SPEC-0019 stays their contract owner.
- Debug-only overrides for agent checks (§3.10).
- Doc updates: `storage-scanning.md`, `overview.md`, specs README, roadmap.

**Out of scope**
- Any UI, catalog strings, `StorageScanDto`, its builder, `ipc.ts` types,
  fixtures, the `rescan_storage` and `reveal_in_finder` commands and their ACL
  (SPEC-0020).
- FDA deep link, re-probe on panel open, the "N places I can't see" row, the
  Downloads opt-in setting and its prompt (SPEC-0019).
- The `scanNodeModules` setting and its checkbox (SPEC-0019 §3.7 adds the
  field to the "Armazenamento" fieldset; until it merges the option is
  `false`).
- Desktop, Documents, iCloud Drive, other volumes; per-snapshot TM sizes (no
  API); any deletion (FR-34, P2). The scanner never writes outside its cache.

## 3. Design

### 3.1 Files

| File | Content | Size |
| --- | --- | --- |
| `storage_scan/mod.rs` | types (§3.3), `spawn`, `request_rescan` (§3.8), `ScanMsg` | ~170 |
| `storage_scan/catalog.rs` | category table, carve-outs, `roots(id, part, home)` (pure) | ~160 |
| `storage_scan/parse.rs` | `getattrlistbulk` buffer → `Entry` (pure) + tests | ~160 |
| `storage_scan/walk.rs` | FFI walker: gate, open, bulk read, DFS stack, budget checks | ~210 |
| `storage_scan/tally.rs` | `Tally`: allocation sum, hard-link set, mount/device/dataless/symlink rules (pure) + tests | ~150 |
| `storage_scan/node_modules.rs` | bounded search rules (pure) + driver | ~130 |
| `storage_scan/snapshots.rs` | `tmutil listlocalsnapshots /` + pure parser | ~60 |
| `storage_scan/cadence.rs` | `next_action` (pure) + tests | ~130 |
| `storage_scan/cache.rs` | JSON v1 load/save (atomic, move-aside), path rebuild + tests | ~170 |
| `storage_scan/worker.rs` | thread loop, QoS, I/O policy, access context, publish | ~190 |
| `storage_scan/live_tests.rs` | temp-tree walks, QoS, sparse file, hard link, mount point (`#[cfg(test)]`) | ~210 |
| `privacy.rs`, `privacy/gate.rs`, `privacy/fda.rs` | SPEC-0019 §3.3–§3.4 code and tests (contract: SPEC-0019) | per SPEC-0019 |
| `state.rs`, `lib.rs` | `storage_scan` and `access` fields, `spawn` in `setup` | small |

No new crate. `libc` 0.2.192 has `getattrlistbulk`, `attrlist`,
`ATTR_CMN_*`/`ATTR_FILE_*` (except `ATTR_CMN_ERROR`), `ATTR_DIR_MOUNTSTATUS`
(`0x4`), `DIR_MNTSTATUS_MNTPOINT` (`0x1`), `FSOPT_PACK_INVAL_ATTRS`,
`QOS_CLASS_BACKGROUND`, `CLOCK_THREAD_CPUTIME_ID`. Missing constants are local,
values from the macOS SDK headers: `ATTR_CMN_ERROR = 0x2000_0000` and
`DIR_MNTSTATUS_TRIGGER = 0x2` (`sys/attr.h`), `SF_DATALESS = 0x4000_0000`
(`sys/stat.h`), `IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES = 3`,
`IOPOL_SCOPE_THREAD = 1`, `IOPOL_MATERIALIZE_DATALESS_FILES_OFF = 1` and
`setiopolicy_np` (`sys/resource.h`); `VREG = 1`, `VDIR = 2`, `VLNK = 5`
(`sys/vnode.h` enum).

### 3.2 Decision: `getattrlistbulk`, one thread, no `jwalk`

Measured 2026-12-20 on this Mac (Mac17,4, 10 cores, macOS 27.0.1) with a
scratch binary (release, warm cache), same rules for both walkers (lstat
semantics, hard links once, allocated bytes, and a device rule: `st_dev` for
std, `ATTR_CMN_DEVID` for bulk). Both matched `du -sk` to the 10 MB.
`ATTR_CMN_DEVID` turned out **not** to detect mount points (it reports the
device of the directory a volume is mounted over; §3.5); no volume is mounted
under this home (`mount` lists none), so the figures below are unaffected,
and the scanner uses the mount-status attribute instead.

| Tree (entries) | std `read_dir` + `metadata`, CPU | `getattrlistbulk`, CPU | at background QoS: std → bulk, CPU (wall) |
| --- | --- | --- | --- |
| `~/Library/Caches` (329 k, 18.8 GB) | 1.8 s | 0.7 s | 5.1–6.7 s → 1.9–2.4 s (6.3–13.2 s → 2.0–3.4 s) |
| `~/Library/Developer` (374 k, 35.2 GB) | 2.7–4.2 s | 2.2–2.7 s | 6.4–6.5 s → 3.7–3.8 s (6.7–6.9 s → 3.9 s) |
| `~/.cargo` (64 k) / `~/.npm` (20 k) | 0.8 / 0.13 s | 0.7 / 0.10 s | `.cargo` bulk wall 17 s: I/O throttled, CPU 0.7 s |

- `getattrlistbulk` returns many entries per syscall with only the requested
  attributes; at background QoS (efficiency cores) it costs **~1.7–2.7× less
  CPU** than one `lstat` per entry. Peak footprint of the bulk walker over
  `~/Library/Developer`: 2.9 MB (`/usr/bin/time -l`).
- `jwalk` would add two crates (`jwalk`, `rayon`) and several threads. It walks
  with the same per-entry `read_dir` + `metadata` calls as the std baseline, so
  its CPU is at least the std column; parallelism only buys wall time, which a
  daily background job does not need and a background budget forbids.
  `overview.md`'s "`jwalk` or `getattrlistbulk`, utility QoS" row becomes
  "`getattrlistbulk`, background QoS".
- Wall time at background QoS varies a lot (throttled I/O); the budget (§3.7)
  is therefore on thread CPU, with a generous wall cap.

### 3.3 Types (`storage_scan/mod.rs`)

Category ids are the wire ids SPEC-0020's `CategoryIdDto` maps 1:1
(`deviceBackups`, `mailMessages`); local snapshots are a report field, not a
category (SPEC-0020 turns the count into its count-only `localSnapshots` row).

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CategoryId { Trash, Downloads, AppCaches, Xcode, PackageCaches, Docker,
                      DeviceBackups, MailMessages, NodeModules }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PartId { DerivedData, Archives, DeviceSupport, Simulators, Npm, Yarn, Pnpm,
                  Bun, Cargo, Gradle, Maven, Pip, Go, Homebrew, CocoaPods,
                  MailData, MessagesAttachments }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CategoryStatus { Measured, Partial, Blocked, Skipped }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasuredPath { pub path: PathBuf, pub bytes: u64 }  // SPEC-0020's reveal input

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryResult {
    pub id: CategoryId,
    pub status: CategoryStatus,
    pub bytes: u64,                 // allocated bytes; 0 when Blocked/Skipped
    pub unreadable_dirs: u32,       // dirs below a root that could not be read: any open error, or not Open in gate
    pub blocked_reason: Option<BlockReason>, // Some only when status == Blocked (SPEC-0019 enum)
    pub parts: Vec<(PartId, u64)>,  // only for multi-part categories, bytes > 0
    pub node_modules_dirs: u32,     // NodeModules only, else 0
    #[serde(skip)]
    pub paths: Vec<MeasuredPath>,   // in memory only, never cached (NFR-4); §3.9
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub scanned_at_unix: u64,       // wall clock when the scan finished
    pub duration_ms: u64,           // awake wall time
    pub cpu_ms: u64,                // thread CPU time
    pub full_disk_access: bool,     // AccessContext.fda == Granted for this scan
    pub categories: Vec<CategoryResult>,  // catalog order; absent ones omitted
    pub local_snapshots: Option<u32>,     // None: tmutil failed
}

#[derive(Clone, Debug, Default)]
pub struct ScanState {
    pub report: Option<Arc<ScanReport>>,  // last good report; kept while running and after a failure
    pub running: bool,                    // requested or in progress (§3.8)
    pub rerun: bool,                      // one AccessChanged scan owed after the current one
    pub last_attempt_unix: Option<u64>,   // end of the last attempt, good or failed
    pub last_failed: bool,                // the last attempt produced no report
    pub last_finished: Option<Instant>,   // for TooSoon (monotonic)
}
```

- **Statuses.** `Measured`: every reachable directory of the tree was read
  (sub-folders that could not be read are counted in `unreadable_dirs`, never
  as blocked places). `Partial`: a budget cap (§3.7) stopped inside it, or
  some of its roots were blocked while others were read; `bytes` is a lower
  bound. `Blocked`: every existing root was refused by `gate` or returned a
  privacy errno per `classify_root_errno` (§3.6); `blocked_reason` says why. `Skipped`: the scan-wide budget ran
  out before it started.
- **Absent** categories (every root missing, `node_modules` not opted in,
  Docker Desktop not installed) are omitted, not reported as zero.
- **Failed attempt**: the home directory could not be resolved, or the scan
  body panicked (`catch_unwind` around one run). `last_failed = true`,
  `report` unchanged, `error!` logged; the next daily or requested scan tries
  again.
- `AppState` gains `pub storage_scan: ScanState` (Default). Written in brief
  locks only (request, scan start, scan end, cache load); never held during a
  walk.

### 3.4 Catalog (`catalog.rs`, pure)

Roots are relative to the home directory (`NSHomeDirectory()`, or the debug
override). Order is the scan order (cheap and likely-blocked first, the search
last). Hard links are attributed to the first category that meets them. The
last column is what SPEC-0019's `gate` (§3.6) gives the root; it is listed
for review and asserted by AC-3, not decided here.

| Category | Part → roots | `gate` result (SPEC-0019 §3.3) |
| --- | --- | --- |
| `trash` | `.Trash` | `Open` only with FDA `Granted`; else `Blocked(FullDiskAccess)` **never touched** |
| `downloads` | `Downloads` | `Blocked(DownloadsNotAllowed)` by default, **never touched**; `Open` only after the SPEC-0019 opt-in; `Blocked(DownloadsDenied)` after a refusal |
| `appCaches` | `Library/Caches` minus carve-outs | `Open` |
| `xcode` | `derivedData` → `Library/Developer/Xcode/DerivedData`; `archives` → `…/Xcode/Archives`; `deviceSupport` → every `…/Xcode/*DeviceSupport` dir; `simulators` → `Library/Developer/CoreSimulator/Devices`, `…/CoreSimulator/Caches` | `Open` |
| `packageCaches` | `npm` `.npm`; `yarn` `Library/Caches/Yarn`; `pnpm` `Library/pnpm/store`; `bun` `.bun/install/cache`; `cargo` `.cargo/registry`, `.cargo/git`; `gradle` `.gradle/caches`, `.gradle/wrapper/dists`; `maven` `.m2/repository`; `pip` `Library/Caches/pip`; `go` `go/pkg/mod`; `homebrew` `Library/Caches/Homebrew`; `cocoaPods` `Library/Caches/CocoaPods` | `Open` |
| `docker` | `Library/Containers/com.docker.docker/Data/vms` (sparse `Docker.raw`: allocated size) | `Open` only with FDA `Granted`; else `Blocked(FullDiskAccess)` **never touched**. Present only if Launch Services knows `com.docker.docker` (`NSWorkspace URLForApplicationWithBundleIdentifier:`, no file access) |
| `deviceBackups` | `Library/Application Support/MobileSync/Backup` | `Open` only with FDA `Granted`; else `Blocked(FullDiskAccess)` **never touched** |
| `mailMessages` | `mailData` → `Library/Mail`; `messagesAttachments` → `Library/Messages/Attachments` | `Open` only with FDA `Granted`; else `Blocked(FullDiskAccess)` **never touched** (one `BlockedPlace` per part) |
| `nodeModules` | bounded search (§3.5) | opt-in (`scanNodeModules`, SPEC-0019 §3.7); every directory gated |

- **Path policy lives only in `privacy::gate`.** The scanner keeps no list of
  forbidden paths of its own; `Skip` paths (Desktop, Documents, iCloud,
  CloudStorage, Photos libraries, `/Volumes`, anything outside home not listed
  here) are never touched nor reported. The scanner adds only entry-level
  rules (§3.5: mount point, other device, dataless, symlink).
- **Carve-outs** are derived, not listed: any other category's root lying
  under `appCaches`'s root (`Yarn`, `pip`, `Homebrew`, `CocoaPods`) is skipped
  by the `appCaches` walk. A test checks every root is under home, no two
  roots overlap except through a carve-out, and no root gets `Skip` from
  `gate`.
- Custom locations (`CARGO_HOME`, npm `cache` config, `HOMEBREW_CACHE`, Docker
  disk image moved) are not honoured: a GUI app does not see shell
  environment. Documented limitation.
- `pub fn roots(id: CategoryId, part: Option<PartId>, home: &Path) ->
  Vec<PathBuf>` lists the static roots (the `deviceSupport` glob is expanded
  by the walker, not here); used by the cache path rebuild (§3.9).

### 3.5 Walk, aggregation and the `node_modules` search

**Walker (`walk.rs`).** Iterative DFS with an explicit stack of absolute
`CString` paths (no recursion; `ENAMETOOLONG` counts as unreadable). For each
directory, **first** `privacy::gate(path, &ctx)`: `Skip` → not touched, not
counted; `Blocked(r)` → not touched, not descended: at a catalog root it
becomes that unit's `BlockedPlace` (§3.6), below a root it only adds
`unreadable_dirs += 1`; `Open` → `openat(home_fd, path below the home,
O_RDONLY | O_DIRECTORY | O_NOFOLLOW_ANY | O_NONBLOCK | O_CLOEXEC)`, where
`home_fd` is the home opened once (the home path itself may contain a
symlink). No component below the home may be a symlink (`ELOOP`): a
symlinked parent such as `~/.cargo` or `~/Library/Developer` is never
followed, since `gate` judges the path text. An `open` error at a catalog or part root goes
through `privacy::classify_root_errno`: `Some(r)` → that unit's
`BlockedPlace`; `None` → `unreadable_dirs += 1`. An `open` error below a root
is never classified: `unreadable_dirs += 1` (SPEC-0019 §3.3). Then
`getattrlistbulk` into one reused 256 KiB buffer with `FSOPT_PACK_INVAL_ATTRS`,
requesting `commonattr = ATTR_CMN_RETURNED_ATTRS | NAME | DEVID | OBJTYPE |
FLAGS | FILEID | ERROR`, `dirattr = ATTR_DIR_MOUNTSTATUS`, `fileattr =
ATTR_FILE_LINKCOUNT | ALLOCSIZE`, then `close`. Regular files are never
opened. Before pushing a child it checks the carve-out set (§3.4) and the
Tally verdict below; `gate` runs again when the child is popped.

**Parser (`parse.rs`, pure).** `parse(buf: &[u8], count: usize) ->
Result<Vec<Entry<'_>>, ParseError>`; `Entry { name: &CStr, kind: Kind
(File|Dir|Symlink|Other), dev: u32, ino: u64, flags: u32, mount_status: u32,
links: u32, alloc: u64, error: u32 }`. Layout: `u32` length,
`attribute_set_t`, then `ATTR_CMN_ERROR` (when returned, it precedes the
name), then the name `attrreference_t`, then the remaining common attributes
in bit order, then `ATTR_DIR_MOUNTSTATUS` (`u32`; directory attributes follow
the common ones), then the file attributes. Attributes not valid for an entry
(mount status on a file, file attributes on a directory) are packed as zero
by `FSOPT_PACK_INVAL_ATTRS` and their bits are clear in the returned set; the
parser reads the returned set, not the request. Every read is bounds-checked;
a length that overruns the buffer is `ParseError`, which marks the directory
unreadable and stops reading it (never a panic). The layout was checked by
the §3.2 benchmark matching `du` byte for byte; the mount-status position by
a scratch run on `/System/Volumes` (§3.2 note, AC-1).

**Tally (`tally.rs`, pure).** `Tally::add(&mut self, e: &Entry, root_dev) ->
Descend` holds the scan-wide hard-link set and per-category sums:
- `error != 0` → `unreadable_dirs += 1` (dir) or ignored (file).
- `Symlink` → ignored, never followed. `Other` (sockets, fifos) → ignored.
- `Dir` with `mount_status & (DIR_MNTSTATUS_MNTPOINT | DIR_MNTSTATUS_TRIGGER)`
  → **never descended**, nothing counted, not unreadable (a mounted SMB,
  sshfs, external or disk-image volume, or an autofs trigger; opening it could
  also raise a removable/network-volume prompt). Logged as a count at `debug`.
  This is the mount-point rule: `ATTR_CMN_DEVID` of such an entry is the
  parent volume's device, so the device check alone misses it (verified with
  the scratch program on `/System/Volumes`: bulk `devid` equal to the parent,
  `lstat` different, mount status `1` exactly on the mounted entries).
- `dev != root_dev` → ignored, never descended (second guard: firmlinks,
  anything the mount flag does not mark).
- `Dir` → descend unless `flags & SF_DATALESS` or carved out.
- `File` with `links > 1` → counted only if `(dev, ino)` is new in the scan.
- Bytes are `ATTR_FILE_ALLOCSIZE` (allocated, so sparse files such as
  `Docker.raw` count what they use). Directory blocks are not counted
  (§3.2: totals still matched `du`).
- Root itself (after `gate` says `Open`): the same no-follow `openat` +
  `fstat`; a symlink in any component below the home (`ELOOP`) or a
  non-directory root is absent; a privacy errno per `classify_root_errno` →
  blocked root; other errors → unreadable.
- Each read root becomes a `MeasuredPath { path, bytes }` of its category
  (a found `node_modules` directory is one path).

**The size is approximate.** APFS clones are counted once per copy (as Finder
does), files change while the scan runs, and hard links are counted once.
How sizes are worded and rounded in the UI is SPEC-0020's decision (it uses
`formatDisk`); this spec only guarantees allocated-bytes semantics and the
AC-14 accuracy.

**Thread I/O policy.** At thread start, besides QoS (§3.8):
`setiopolicy_np(IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES, IOPOL_SCOPE_THREAD,
IOPOL_MATERIALIZE_DATALESS_FILES_OFF)` so no metadata read can make a file
provider download anything. A non-zero return is logged at `warn` and the
scan still runs (the `SF_DATALESS` rule and `gate`'s `Skip` rows still apply).

**`node_modules` (`node_modules.rs`).** Only when `ScanOptions.node_modules`,
read from `Settings.scan_node_modules` at the start of each scan (SPEC-0019
§3.7; `false` until SPEC-0019 merges). Search roots: the home's direct children that are
directories, not hidden, and not in {`Library`, `Desktop`, `Documents`,
`Downloads`, `Pictures`, `Movies`, `Music`, `Public`, `Applications`}. The
search descends at most 6 levels below home, skips hidden directories, applies
`gate` and the Tally entry rules (mount point, device, dataless) to every
directory, and stops descending at a directory named `node_modules`, whose
whole tree is then tallied into the category (nested ones are inside it).
Search visits (directories opened while searching, not tallying) are capped at
200 000; at the cap the category is `Partial`.

**Time Machine (`snapshots.rs`).** `Command::new("/usr/bin/tmutil")
.args(["listlocalsnapshots", "/"])` with stdin null, a 10 s timeout (kill on
expiry), local only. Pure `count_snapshots(stdout) -> u32` counts lines that
start with `com.apple.TimeMachine.`. Non-zero exit, timeout or spawn error →
`None` and one `warn!`.

### 3.6 Access policy: SPEC-0019's `privacy` module

**Decision (resolves the draft conflict).** SPEC-0019 is the only owner of
the FDA probe, the path gate, errno classification, the access context, the
access state and the debug override. No probe, gate or path list lives under
`storage_scan/`, and there is no `BREATHBAR_SCAN_FDA`. Because this spec merges
first, its PR writes `privacy/gate.rs` (`gate`, `classify_root_errno`),
`privacy/fda.rs` (`pub fn probe(home: &Path, opener: &dyn Opener) ->
FdaState`), `access_context` and a minimal `AccessState { fda, checked_at,
downloads_denied, blocked }` with `refresh(app, BeforeScan)` **to SPEC-0019
§3.3–§3.4 verbatim**, with SPEC-0019's AC-1 to AC-3 and AC-21 tests;
SPEC-0019's PR adds the rest (`Launch`/`PanelShown` triggers, publish on
change, `awaiting_grant`, the opt-in settings, commands, UI). Any change to
that contract is made in SPEC-0019 first.

Per scan, at the start:
1. `let real = privacy::refresh(app, BeforeScan)` (synchronous re-probe on
   this thread; on change SPEC-0019 logs and publishes).
2. `ctx = privacy::access_context(home, real, scan_downloads,
   AccessState.downloads_denied, fake)`. `scan_downloads` comes from the
   settings file; until SPEC-0019 adds the field it is `false`, so Downloads
   is `Blocked(DownloadsNotAllowed)` and never touched. `fake` is the debug
   override (§3.10); `None` in release builds.
3. Walk with `gate` before every path syscall (§3.5). Without FDA (`Denied`
   or `Unknown`) `gate` blocks `.Trash`, `Library/Mail`,
   `Library/Messages`, `MobileSync` and `Library/Containers` **before any
   syscall**: the scanner never relies on a silent `EPERM` (SPEC-0019 §3.3).

At the end, in the same brief lock that stores the report:
- `AccessState.blocked = Some(list)`: SPEC-0019's `BlockedPlace { category,
  part, root, reason }`, **one per catalog unit** `(category, part)` whose
  root was refused by `gate` or by `classify_root_errno` (the first such
  root of the unit), in catalog order. Directories below a root are never
  in the list: they only count in `unreadable_dirs` (§3.5). So the list holds
  a handful of entries and needs no cap. Kept in `AppState` only: never
  written to the cache, never logged above `debug`, never in a log line as a
  path (counts only at `info`). After a launch from cache it stays `None`
  until the first scan (SPEC-0019: "None until SPEC-0018's first scan").
- If `classify_root_errno` returned `DownloadsDenied`,
  `AccessState.downloads_denied = true` (SPEC-0019 §3.3).

`Unknown` FDA is treated like `Denied` (SPEC-0019); `ScanReport.full_disk_access`
is `ctx.fda == Granted`.

### 3.7 Cost budget

| Limit | Value | When hit |
| --- | --- | --- |
| Thread CPU per scan (`CLOCK_THREAD_CPUTIME_ID`) | 60 s | current category `Partial`, the rest `Skipped` |
| Awake wall time per scan (`Instant`) | 15 min | same |
| Entries per category | 3 000 000 | that category `Partial`; scan continues |
| `node_modules` search visits | 200 000 | `nodeModules` `Partial` |
| Hard-link set | ≤ 1 000 000 pairs (~32 MB worst case) | further multi-link files counted without dedup; category `Partial` |

The `BlockedPlace` list needs no cap: it has at most one entry per catalog
unit `(category, part)` (§3.6).

Checks run after each directory, so overshoot is at most one directory. The
measured full scan on this Mac is ~7 s CPU at background QoS (§3.2), an
order of magnitude under the cap; spread over a day it is far below NFR-1's
1 % average. Expected peak footprint increase: < 10 MB (AC-12 measures).

### 3.8 Thread, cadence and requests

`storage_scan::spawn(app)` is called in `setup` after `sampler::spawn`. Thread
`breathbar-scanner`: first `pthread_set_qos_class_self_np(QOS_CLASS_BACKGROUND,
0)` (non-zero → `error!`, continues, as the sampler does), then the I/O policy
(§3.5), then it loads the cache (§3.9) into `AppState`. Background QoS also
puts its disk I/O in the throttled tier. It is never joined; quitting mid-scan
loses only that scan (the cache write is atomic).

Loop: `rx.recv_timeout(wait)` on `ScanMsg { Rescan(RescanWhy) }`, where `wait`
comes from the pure planner:

```rust
pub enum Trigger { Daily, OnDemand }
pub enum Action { Scan(Trigger), Wait(Duration) }
pub fn next_action(now_unix: u64, since_launch: Duration, last: Option<u64>,
                   rescan: bool, low_power: bool, hot: bool) -> Action;
```

- `rescan` → `Scan(OnDemand)` (ignores power and thermal state).
- Before `LAUNCH_DELAY` (120 s) → `Wait(remaining)`.
- **Due** when `last` is `None`, `now − last ≥ 24 h`, or `now < last − 1 h`
  (clock set back). **Overdue** when `last` is `None`, `now − last ≥ 72 h`, or
  the clock was set back.
- Due and `hot` → `Wait(TICK)`, always (`hot` = `matches!(thermal,
  ThermalState::Serious | ThermalState::Critical)` from `AppState.latest`;
  `ThermalState` has no ordering).
- Due, not hot, `low_power` and not overdue → `Wait(TICK)`.
- Otherwise due → `Scan(Daily)`. So Low Power Mode delays the daily scan by at
  most ~72 h (FR-41 keeps holding for users who never turn it off); heat
  always defers.
- Not due → `Wait(min(TICK, time until due))`. `TICK` = 1 h. The thread wakes
  at most once an hour; sleep pauses `recv_timeout`, so the first tick after a
  wake catches a stale scan.

**`request_rescan`** (no command here; SPEC-0020 defines and registers
`rescan_storage`, which calls it with `User`; SPEC-0019's access-change path
and its Downloads / `node_modules` settings hooks call it with
`AccessChanged`):

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RescanOutcome { Started, AlreadyRunning, TooSoon }
pub enum RescanWhy { User, AccessChanged }
pub fn request_rescan(app: &AppHandle, why: RescanWhy) -> RescanOutcome;
// pure core, unit-tested:
pub fn decide(s: &mut ScanState, why: RescanWhy, now: Instant) -> RescanOutcome;
```

`decide` runs under **one** brief `AppState` lock, and the flag it sets is the
guard, so two quick calls cannot both start a scan:
- `running` → `User`: `AlreadyRunning`; `AccessChanged`: set `rerun = true`,
  `AlreadyRunning` (at most one owed scan, never a queue).
- `User` and `last_finished` < 60 s ago → `TooSoon` (an `AccessChanged`
  request ignores this: access really changed).
- Else set `running = true` **before** the lock is released, then send
  `Rescan` → `Started`. If the send fails (scanner thread gone): `running =
  false`, `error!`, `TooSoon` (the UI keeps showing the current result).

**Scan run.** Lock: `running = true` (already true for a request). Access
context (§3.6), walk categories in catalog order, count snapshots, build the
`ScanReport`. Lock: `report = Some(Arc::new(..))`, `AccessState.blocked`,
`running = false`, `last_finished = now`, `last_attempt_unix = now`,
`last_failed = false` (a failed attempt sets `last_failed = true` and leaves
`report`). Then the worker **drains** the channel with `try_recv`: queued
`Rescan(User)` messages are dropped (the scan that just ended answers them);
if `rerun` was set or an `AccessChanged` message was drained, it clears
`rerun` and runs exactly one more scan. Save the cache. Log
`info!("scan: {trigger:?} done in {ms} ms, cpu {cpu} ms, fullDiskAccess={fda},
{n} categories, {blocked} blocked, {partial} partial, {mounts} mount points
skipped")`; debug builds with `BREATHBAR_FAKE_FDA` add `probed={real:?}`
(§3.10). Per-category sizes at `debug`; paths never above `debug` (SPEC-0001
log rule). The panel sees the result on its next `health:update` (≤ 2 s while
open); no new event.

### 3.9 Cache (`cache.rs`)

`app_data_dir()/storage-scan.json`, next to `settings.json`:

```json
{ "version": 1, "report": { "scannedAtUnix": 1797760800, "durationMs": 6400,
  "cpuMs": 5900, "fullDiskAccess": false, "localSnapshots": 0, "categories": [
  { "id": "xcode", "status": "measured", "bytes": 35180000000, "unreadableDirs": 0,
    "blockedReason": null,
    "parts": [["derivedData", 21000000000]], "nodeModulesDirs": 0 } ] } }
```

- Ids and byte counts only: no paths, no file names (NFR-4). `paths` and the
  `BlockedPlace` list are never serialised.
- **Path rebuild on load** (so SPEC-0020 can reveal a cached category): for
  each `Measured`/`Partial` category except `nodeModules`, `paths` =
  `catalog::roots(id, part, home)` plus the `deviceSupport` glob (one
  `read_dir` of `Library/Developer/Xcode`, an `Open` path), each with its
  part's bytes, or the category's bytes when single-part: an ordering hint,
  exact per-path bytes return with the next scan. `nodeModules` has no paths
  after a load (project paths are never cached). Rebuilt paths still go
  through `gate` in SPEC-0020 before any touch.
- `to_json`/`from_json` pure. Unknown ids or statuses, `version` ≠ 1 or bad
  JSON → `CacheError`: the file is moved to `storage-scan.bad.json` (SPEC-0008
  helper), `error!` logged, no report until the next scan (launch delay, then
  due because `last` is `None`).
- Save with `atomic_file::write_atomic`. Save failure → `error!`; the report
  still lives in `AppState`. `app_data_dir()` failure → no cache this run.
- At launch the cached report is loaded as is, with `last_attempt_unix =
  scannedAtUnix`; `last` for the planner is `report.scanned_at_unix`.

### 3.10 Debug-only overrides (`cfg(debug_assertions)`, read once in `setup`)

- `BREATHBAR_SCAN_HOME=<dir>`: scan a fixture tree instead of the home.
- **FDA**: SPEC-0019's `BREATHBAR_FAKE_FDA=granted|denied|unknown` is the only
  override; its rules are SPEC-0019 §3.4 (`access_context`, AC-21), not
  restated here. In short: the UI always shows the fake; the scan context can
  only narrow (`denied`/`unknown` honoured on the real home, so `gate` blocks
  every FDA-only place and container without touching it; `granted` honoured
  only with `BREATHBAR_SCAN_HOME`, otherwise the real probe value is used and
  a `warn!` logged).
  - With any fake set, the scan log line adds `probed={real:?}`, the value
    `refresh(BeforeScan)` returned (§3.8).
- `BREATHBAR_SCAN_CACHE=<path>`: cache path (agent checks never touch the real
  file). `BREATHBAR_SCAN_DELAY_SECS=<n>`: replaces `LAUNCH_DELAY`.
- `BREATHBAR_SCAN_NODE_MODULES=1`: sets the option before SPEC-0019's
  setting exists (debug only; the setting is the release path).
Release builds ignore all of them (no code path reads them).

### 3.11 Hand-off to SPEC-0020 (no DTO here)

SPEC-0020 owns `StorageDto.scan: StorageScanDto`, its builder
(`panel_dto/storage_scan.rs`), the `rescan_storage` command with its
`RescanAck` wrapper and ACL, `ipc.ts` types and all fixtures. This spec
provides, in `AppState`:
- `storage_scan: ScanState` (§3.3): `running`, `last_attempt_unix`,
  `last_failed`, and the last good `Arc<ScanReport>` with per-category status,
  bytes, parts, `unreadable_dirs` (with the status, SPEC-0020's `complete`
  flag) and `paths: Vec<MeasuredPath>` (reveal; §3.9 for cached reports).
- `local_snapshots: Option<u32>` in the report; SPEC-0020 shows it as its
  count-only `localSnapshots` row.
- `request_rescan(app, RescanWhy::User) -> RescanOutcome` (§3.8).
- Category ids equal SPEC-0020's `CategoryIdDto` names one for one (plus its
  `localSnapshots`, built from the field above).
- `panel_dto::build`'s two call sites clone `ScanState` (an `Arc` and a few
  scalars) in their existing brief lock; that threading is SPEC-0020's change.

Until SPEC-0020 merges, scan results are visible only in `AppState` and the
`info!` line.

## 4. Acceptance criteria

- [x] AC-1: `parse` decodes hand-built buffers: file, dir, symlink, `Other`,
  an entry with `ATTR_CMN_ERROR`, invalid attrs packed as zero (mount status
  on a file, file attrs on a dir), a dir with mount status
  `DIR_MNTSTATUS_MNTPOINT`, a dir with `DIR_MNTSTATUS_TRIGGER`, two entries
  back to back; plus one buffer recorded from a real `getattrlistbulk` on
  `/System/Volumes` (checked in as bytes) whose mounted entries parse with
  mount status 1; a truncated or overrunning length gives `ParseError`, no
  panic.
- [x] AC-2: `Tally` (pure): a hard link seen twice (also across two
  categories) counts once, in the first; symlinks ignored; a dir flagged as
  mount point or trigger **with the same `dev` as the root** is not descended
  and not counted as unreadable; other-device dirs and files ignored and not
  descended; `SF_DATALESS` dirs not descended; sums use allocated bytes; error
  entries increment `unreadable_dirs`.
- [x] AC-3: Catalog: every root is relative and under home; no root gets
  `Skip` from `privacy::gate`; derived carve-outs remove exactly `Yarn`, `pip`,
  `Homebrew`, `CocoaPods` from `appCaches`; with a default `AccessContext`
  (`fda: Denied`, no opt-in) `gate` gives `downloads` →
  `Blocked(DownloadsNotAllowed)`, `trash`, `docker`, `deviceBackups` and both
  `mailMessages` parts → `Blocked(FullDiskAccess)`, and `Open` for every
  other root; with `fda: Granted` and the opt-in, every root is `Open`. No FDA
  probe, gate or path list exists under `storage_scan/` besides the catalog
  roots, and no `BREATHBAR_SCAN_FDA` anywhere (grep test).
- [x] AC-4: Fixture home, `fda: Denied`, no Downloads opt-in: `downloads` is
  `Blocked(DownloadsNotAllowed)`; `trash`, `docker`, `deviceBackups` and
  `mailMessages` are `Blocked(FullDiskAccess)`; the walker never calls
  `open`/`lstat` under any of those roots (walker records attempted paths in
  test builds). With `fda: Granted`: a fixture catalog root made `0o000`
  (`EACCES`) gives exactly one `BlockedPlace { category, part, root, reason:
  System }` for its unit; a `0o000` sub-folder below an `Open` root gives
  `unreadable_dirs = 1`, status `Measured` and no `BlockedPlace`.
  `AccessState.blocked` has at most one entry per `(category, part)`; the
  cache JSON contains none of them.
- [x] AC-5: Live temp tree (CI): nested dirs, a 1 GiB `set_len` sparse file with
  4 KiB written, a hard link, a symlink to a large outside dir, a 0o000 dir,
  and a mount point: a 1 MB APFS disk image (`hdiutil create`, then `hdiutil
  attach -nobrowse -mountpoint <tree>/mnt`, detached at the end) holding a
  file; totals equal `Σ st_blocks × 512` computed by the test with
  `symlink_metadata` over the tree **excluding** `mnt`; the symlink and the
  mounted volume add nothing and are not entered (attempted-path record); the
  0o000 dir gives `unreadable_dirs = 1`; the sparse file counts its
  allocation, not 1 GiB.
- [x] AC-6: `node_modules` rules: skip list, hidden dirs, depth 6, no search
  inside a found `node_modules`, gate and mount-point rules applied to every
  searched dir, visit cap → `Partial`; option off → absent.
- [x] AC-7: Budgets: tiny injected caps produce `Partial` then `Skipped`
  exactly as §3.7 says; entry cap affects only its category.
- [x] AC-8: `next_action` table: launch delay, no `last`, 24 h boundary
  (−1 s / 0 / +1 s), clock set back > 1 h, low power defers a due daily scan
  below 72 h and not at 72 h (−1 s / 0), `Serious` and `Critical` defer even
  past 72 h, `Fair` does not defer, neither power nor heat defers on-demand,
  wait never exceeds 1 h.
- [x] AC-9: `decide` (pure): `Started` when idle; `AlreadyRunning` while
  running; `TooSoon` < 60 s after a finish for `User`, `Started` for
  `AccessChanged`; **two calls in a row** give `Started` then
  `AlreadyRunning`; `AccessChanged` while running sets `rerun`. Worker test
  (fake scan body): two quick `User` requests plus a daily wake run exactly
  one scan; `rerun` runs exactly one more.
- [x] AC-10: Cache: round trip; bad JSON, `version: 2`, unknown id → moved to
  `storage-scan.bad.json`, no report; the JSON has no `/` character in any
  value (no paths); the cached report reaches `AppState` at thread start with
  rebuilt `paths` for catalog categories and none for `nodeModules`.
- [x] AC-11: `count_snapshots` on sample outputs (0, 2, header only, garbage);
  a failed attempt (injected panic) sets `last_failed`, keeps the previous
  report and updates `last_attempt_unix`.
- [x] AC-12: Thread runs at `QOS_CLASS_BACKGROUND` (live test, like the
  sampler's). Agent check on this Mac: debug bundle launched with
  `BREATHBAR_FAKE_FDA=denied` and a temp `BREATHBAR_SCAN_CACHE` through
  LaunchServices (`open -n <bundle> --env …`, so the app, not the terminal, is
  the TCC responsible process), real home. The agent **aborts and records
  why** if the scan log line shows `fullDiskAccess=true` or `probed=Granted`.
  Otherwise: a full scan finishes with thread CPU ≤ 30 s; peak footprint
  increase ≤ 20 MB (`footprint`/`vmmap --summary` before and after); the log
  line of §3.8 appears; values recorded in §7.
- [ ] AC-13: No privacy prompt without opt-in: on a build signed with the
  project certificate (`scripts/sign-local.sh --debug`, SPEC-0024), launched
  with `open -n`, without FDA and without the Downloads opt-in, an on-demand
  scan (`request_rescan` through the debug path or SPEC-0020's button once
  merged) produces no TCC request for the bundle id in `log show --last 10m
  --predicate 'subsystem == "com.apple.TCC"'`, and the report has `trash`,
  `deviceBackups` and `mailMessages` `blocked` (`fullDiskAccess`),
  `downloads` `blocked` (`downloadsNotAllowed`), and `docker` `blocked`
  (`fullDiskAccess`) if Docker Desktop is installed, otherwise absent; §7
  records which case applied. The owner confirms on screen that no dialog
  appeared (owner checklist).
- [ ] AC-14: Accuracy (NFR-3): for each `open` category on this Mac, `bytes`
  is within 1 % of `du`, computed as: one `du -skx` invocation over **all** of
  the category's roots (so hard links are counted once across the set, like
  the scanner's first-category attribution, and mount points are not
  crossed), minus one `du -skx` invocation over its carve-out roots (for
  `appCaches`). Owner check: `~/Library/Developer` within 5 % of Finder's Get
  Info "on disk" (owner checklist; repeats at the M5 exit with FDA).
- [x] AC-15: Read-only: no `unlink`, `rename`, `write` or `open` of a regular
  file in `storage_scan/` except `cache.rs` (code review + a grep test for
  `remove_file|remove_dir|O_WRONLY|O_RDWR|File::create` outside `cache.rs`).

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1, AC-2, AC-3, AC-6, AC-7, AC-8, AC-9 (`decide`), AC-11 | unit tests in `parse`, `tally`, `catalog`, `node_modules`, `cadence`, `mod`, `snapshots`, `worker` | yes |
| AC-4, AC-5, AC-9 (worker) | `storage_scan::live_tests` on a temp tree (runs on CI's macOS runner) | yes |
| AC-10 | `cache` tests with temp paths | yes |
| AC-12 | live QoS test (yes); full-scan measurement by the agent (no) | partly |
| AC-13 | agent: signed debug build + TCC log; owner: on-screen check | no |
| AC-14 | agent: `du -skx` comparison script on `open` roots only; owner: Finder | no |
| AC-15 | source grep test + review | yes |

## 6. Risks and open questions

- **Access policy ownership (decided).** SPEC-0019's `privacy` module is the
  only policy; this spec adopted its probe (`privacy::fda::probe`: Safari,
  .Trash, Mail, Messages), `Unknown` state, Downloads opt-in (blocked by
  default, separate TCC prompt, `NSDownloadsFolderUsageDescription`),
  root-only `BlockedPlace` list, `access_context` and `BREATHBAR_FAKE_FDA`
  (fake `granted` honoured only with a fixture home: SPEC-0019 §3.4,
  AC-21). SPEC-0018 writes that code first (merge order) to SPEC-0019's text.
- **FDA-only places without FDA (decided, cross-spec pass).** `gate` blocks
  them before any syscall, so the scanner never relies on the silent `EPERM`
  that SPEC-0019 §3.1 measured; only SPEC-0019's probe opens four of them.
  AC-13 re-checks on the signed build that no TCC request appears.
- **DTO ownership (decided, this revision).** SPEC-0020 owns `StorageScanDto`,
  its builder, `rescan_storage`/`RescanAck`, fixtures and the size wording
  (`formatDisk`); this spec dropped its DTO, `ipc.ts` and fixture changes and
  the "about N GB" contract, and renamed `iosBackups`/`mail` to
  `deviceBackups`/`mailMessages`. Local snapshots stay a report field.
- **Mount points.** `ATTR_CMN_DEVID` misses them; the mount-status flag is the
  rule, device the backup. The AC-5 disk image needs `hdiutil attach` without
  root on CI's runner; if the runner refuses, AC-5's mount part falls back to
  the recorded buffer of AC-1 plus a local run, recorded in §7.
- **macOS 14+ App Data prompt** for `~/Library/Containers`: avoided by `gate`
  (never touched without FDA). Whether FDA fully suppresses it for Docker's
  container is verified by SPEC-0019 with FDA granted (owner).
- **Prompts inside `~/Library/Caches`**: some subfolders return EPERM (9 on
  this Mac), silently in the benchmark. They are below an `Open` root, so they
  only count in `appCaches`'s `unreadable_dirs` (SPEC-0020 then shows the row
  as "at least"); they are never `BlockedPlace`s. AC-13 checks for prompts on
  the signed build; if one appears, SPEC-0019's gate gains a `Skip` row.
- **`getattrlistbulk` layout** relies on the documented order and the
  benchmark; AC-1 pins it with fixed and recorded buffers and AC-5/AC-14
  against `st_blocks`/`du`.
- **Clones and moving files** make sums approximate (NFR-3 tolerance, AC-14).
- **Custom cache paths** and Docker alternatives (OrbStack, Colima) are not
  measured; candidates for a later spec.
- **TM snapshots** have no size API; only the count is reported.

## 7. Verification

Run 2026-12-20 on macOS 27.0.1 (Mac17,4), this worktree, debug bundle started
with `open -n --env …` (LaunchServices, so the app is the TCC responsible
process). Another agent's bundle ran at the same time; this run's lines were
told apart by the `scan:` target and by pid in the TCC log.

```bash
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
bun install --frozen-lockfile && bun run typecheck && bun run test && bun run build
bun tauri build --debug
B=src-tauri/target/debug/bundle/macos/Breathbar.app
open -n --env BREATHBAR_FAKE_FDA=denied --env BREATHBAR_SCAN_CACHE=$SCRATCH/scan.json --env BREATHBAR_SCAN_DELAY_SECS=25 "$B"
footprint <pid>                      # before (12 s) and after the scan
/usr/bin/log show --last 13m --predicate 'subsystem == "com.apple.TCC"'
```

| AC | Result |
| --- | --- |
| AC-1 | Pass. `parse::tests`: file, dir, symlink, `Other`, an error entry (also one with only `RETURNED_ATTRS` + `ERROR`), file without mount status and dir without file attributes, `MNTPOINT`, `TRIGGER`, two entries back to back, truncated/overrunning lengths, a name reference outside the entry, an unrequested attribute. `testdata/system_volumes.bin` (888 bytes, recorded with a scratch C program on `/System/Volumes`): exactly the seven entries `mount` lists (`Hardware`, `Update`, `Preboot`, `xarts`, `VM`, `Data`, `iSCPreboot`) have mount status 1, and every entry has the parent's `devid`. Layout finding: attributes not valid for an entry are **absent** (not zero-packed) and their bits clear, even with `FSOPT_PACK_INVAL_ATTRS`; `ATTR_CMN_ERROR` is returned (value 0) for every entry; the parser follows the returned set |
| AC-2 | Pass. `tally::tests` |
| AC-3 | Pass. `storage_scan::tests` (roots relative and under home, never `Skip`; derived carve-outs = `Yarn`, `pip`, `Homebrew`, `CocoaPods`; default/granted verdicts per root; grep: no probe, gate or path list under `storage_scan/`, no scanner FDA variable anywhere); `privacy::tests` for SPEC-0019 AC-1…AC-3 and AC-21 |
| AC-4 | Pass. `live_tests::ac4_*`: denied context → five categories `blocked` with the §3.4 reasons, six `BlockedPlace`s (one per unit), attempted-path record has nothing under the FDA roots, `Library/Containers`, `Library/Messages` or the skipped media cache; granted context: `.npm` at `0o000` → one `BlockedPlace { packageCaches, npm, ~/.npm, System }`, a `0o000` sub-folder of `Library/Caches` → `unreadable_dirs = 1`, `measured`. The cache JSON has no `BlockedPlace` (no paths at all, AC-10) |
| AC-5 | Pass, mount part included. `hdiutil create -size 4m -fs APFS` + `attach -nobrowse -mountpoint` worked without root (1 MB APFS images are too small to hold the test file, hence 4 MB); total = Σ `st_blocks × 512` over the tree minus `mnt`; symlink to `/usr` and `mnt` never in the attempted record; `mounts_skipped = 1`; `unreadable_dirs = 1`; sparse file counted < 1 MiB |
| AC-6 | Pass. `node_modules::tests` (rules) and `live_tests::ac6_node_modules_search` (depth 6 found, 7 not; nested and hidden ignored; `Documents`/`Music` at the top skipped and never touched; visit cap 2 → `partial`; option off → absent) |
| AC-7 | Pass. `live_tests::ac7_budgets`: CPU cap 0 → `trash`/`downloads` blocked, `appCaches` `partial`, `xcode`, `packageCaches`, `docker` `skipped`; entry cap 3 → only `appCaches` `partial` |
| AC-8 | Pass. `cadence::tests` + `worker::tests::hot_is_serious_or_critical` |
| AC-9 | Pass. `storage_scan::tests::decide_rules`; `worker::tests` (two `User` requests + daily wake → one scan; `AccessChanged` during a scan → exactly one more; queued `AccessChanged` drained → one more) |
| AC-10 | Pass. `cache::tests` (round trip, bad JSON / version 2 / unknown id / unknown status moved to `storage-scan.bad.json`, no `/` in the JSON) and `worker::tests::cached_report_reaches_state_with_rebuilt_paths` |
| AC-11 | Pass. `snapshots::tests`, `worker::tests::failed_attempt_keeps_the_previous_report` (injected panic) |
| AC-12 | Pass (agent). Live QoS test passes. Bundle run, real home, `BREATHBAR_FAKE_FDA=denied`: log `scan: Daily done in 141375 ms, cpu 15443 ms, fullDiskAccess=false, 7 categories, 4 blocked, 0 partial, 0 mount points skipped, probed=Denied` (no abort condition). CPU 15.4 s ≤ 30 s (debug build); `phys_footprint` 25 MB before, 27 MB after, peak 28 MB (+3 MB ≤ 20 MB). The wall time includes ~111 s blocked on the prompt of AC-13 |
| AC-13 | **Failed on the first run, fixed, not re-verified.** No project certificate exists yet (`packaging/macos/` absent, SPEC-0024 owner step pending), so the run used the ad-hoc debug bundle. TCC log for this pid: `kTCCServiceSystemPolicyAllFiles preflight=no` from sandboxd at the probe (result `authValue=0`, no `AUTHREQ_PROMPTING`: silent, see SPEC-0019 §9), and **one `kTCCServiceMediaLibrary` prompt** (`AUTHREQ_PROMPTING`) 24 ms into the `appCaches` walk, answered "Allow" on screen 111 s later (`authValue=2, authReason=2`). The path is not logged; the walk order points at `~/Library/Caches/com.apple.iTunesCloud`. Fix: SPEC-0019's `gate` gained `Skip` rows for the Apple media caches (§9). Not re-run, because a new ad-hoc build is a new TCC identity and an incomplete fix would show the user another prompt. 2026-12-20 update: the identity exists (SPEC-0024). SPEC-0024 AC-10's signed release bundle (no FDA, no Downloads opt-in) ran a user scan with 0 `AUTHREQ_PROMPTING` lines and 4 blocked categories. Still needed for AC-13: the full TCC log for the bundle id (no request at all) and the report's blocked reasons on a `sign-local.sh --debug` build, plus the owner's on-screen confirmation (sweep item 11). Report shape was as expected: `trash`, `deviceBackups`, `mailMessages` blocked (`fullDiskAccess`), `downloads` blocked (`downloadsNotAllowed`), `docker` absent (Launch Services does not know `com.docker.docker` on this Mac). Owner checklist |
| AC-14 | Agent part pass. `du -skx` (one invocation per category's roots): `appCaches` 16 871 260 160 B (`du` minus carve-outs: 16 871 260 160, equal), `packageCaches` 22 879 981 568 (equal), `xcode` 35 158 462 464 vs 35 175 493 632 (0.05 %, `DerivedData` changed between the two). That run read the media caches (granted mid-scan); with the new `Skip` rows `appCaches` is ~15 MB (0.09 %) lower than `du`. Finder check: owner |
| AC-15 | Pass. `storage_scan::tests::read_only_outside_cache` (test files excluded: they build temp trees) |

## 8. Implementation log

- `privacy.rs`, `privacy/gate.rs`, `privacy/fda.rs`, `privacy/tests.rs`: the
  minimal SPEC-0019 code, written to its §3.3–§3.4 text: `FdaState`, `Gate`,
  `BlockReason`, `AccessContext`, `BlockedPlace`, `AccessState { fda,
  checked_at, downloads_denied, blocked }`, `Trigger::BeforeScan`, `FakeFda`,
  `access_context`, `refresh` (+ testable `refresh_with`), `real_home`
  (`NSHomeDirectory`, feature `NSPathUtilities` of the existing
  `objc2-foundation`; no new crate).
- `storage_scan/`: `mod.rs` (types, `decide`, `request_rescan`, `ScanConfig`,
  `spawn`), `catalog.rs`, `parse.rs`, `tally.rs`, `walk.rs` (`DirReader`,
  `Walker`, `Budget`, `Limits`), `node_modules.rs`, `snapshots.rs`,
  `cadence.rs`, `cache.rs`, `run.rs` (the per-category scan body, split out of
  `worker.rs` to stay under 400 lines), `worker.rs` (`Env` trait, `run_loop`,
  `run_once`, `Live`), tests. `state.rs` gains `storage_scan` and `access`;
  `lib.rs` calls `storage_scan::spawn` after `sampler::spawn`.
- Deviations:
  - **Atomic write**: at first SPEC-0013's `atomic_file::write_atomic` was not
    on `main`, so `cache::save` wrote `<file>.tmp`, `sync_all`, `rename`
    inline. Resolved on the rebase onto SPEC-0013 (below). The move-aside
    stays inline (SPEC-0008 has no shared helper, only the same inline
    rename).
  - **Settings**: `scanDownloads`/`scanNodeModules` do not exist yet; the scan
    uses `false` (and `BREATHBAR_SCAN_NODE_MODULES=1` in debug builds).
  - **Planner `last`** is `last_attempt_unix` (equal to
    `report.scanned_at_unix` after a load), so a failed attempt waits for the
    next daily slot instead of retrying in a loop.
  - `next_action_with(launch_delay, …)` carries `BREATHBAR_SCAN_DELAY_SECS`;
    `next_action` keeps the spec's signature.
  - **Docker presence**: `URLForApplicationWithBundleIdentifier` runs on the
    main thread (`run_on_main_thread`, 2 s timeout, else absent).
  - After the budget runs out, a remaining category is reported `skipped` only
    if it is not absent (a `gate`-blocked root or an existing root directory:
    `gate` + the no-follow `stat_dir` only).
  - The `node_modules` search opens directories at depth ≤ 5 and matches
    `node_modules` at depth ≤ 6 (home = 0).
  - The info log line counts categories with status `blocked`.
  - `request_rescan` and `ScannerHandle.tx` carry `#[allow(dead_code)]` until
    SPEC-0019/0020 call them; no debug trigger was added, so AC-13's scan is
    the first daily scan (`BREATHBAR_SCAN_DELAY_SECS`, empty cache).
- Problems: see the devlog (MediaLibrary prompt; bulk layout).
- Code review fixes (2026-12-20): `lstat` and `O_NOFOLLOW` only refused a
  symlink in the last component, so a symlinked ancestor of a root
  (`~/.cargo`, `~/.gradle`, `~/Library/Developer` moved to an external
  disk) was walked in full, with `root_dev` taken from the foreign volume.
  New `privacy/nofollow.rs`: the home is opened once and every directory
  below it is opened with `openat(home_fd, rel, O_NOFOLLOW_ANY)`.
  `DirReader::lstat` became `stat_dir` (`openat` + `fstat`, `ELOOP` → root
  absent, unreadable below a root); `DirReader::new` takes the home. The
  `*DeviceSupport` listing is one function (`walk::device_support_dirs`,
  behind `gate`) used by the walker and by `cache::rebuild_paths` (was
  `fs::read_dir`). `fda::Opener::open_dir` takes `(home, rel)` and
  `RealOpener` uses the same no-follow open (SPEC-0019 §3.4 still names
  `open(…O_NOFOLLOW…)`; its flags are now `O_NOFOLLOW_ANY` via `openat`). Regression tests:
  `storage_scan/nofollow_tests.rs` (symlinked `~/.cargo` and
  `~/Library/Developer`: no cargo part, no Xcode bytes, nothing entered
  below them, non-canonical temp home still read) and
  `privacy::tests::real_opener_refuses_symlinked_ancestor`.
- Rebase onto SPEC-0013 (2026-12-20): conflicts only in docs (CHANGELOG,
  devlog index, owner checklist, architecture overview), resolved keeping
  both sides; `state.rs`, `lib.rs` (scanner spawned after the sampler, after
  SPEC-0013's settings setup) and `Cargo.toml` merged cleanly. `cache::save`
  now calls `atomic_file::write_atomic` (same `<file>.tmp`, `sync_all`,
  rename; the cache tests are unchanged and pass). SPEC-0019 §3.4/AC-1 now
  describe the probe's `openat(home_fd, rel, …O_NOFOLLOW_ANY…)` through
  `privacy::nofollow`.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M5 start |
| 2026-12-20 | Revised after independent review | Mount points: request `ATTR_DIR_MOUNTSTATUS`, never descend `MNTPOINT`/`TRIGGER` (device kept as second guard), §3.2 note, AC-1/2/5. Access policy: SPEC-0019's `privacy` module is the only owner (probe, `gate`, `classify_errno`, `BREATHBAR_FAKE_FDA`, Downloads opt-in); `fda.rs` and `BREATHBAR_SCAN_FDA` dropped; scanner emits `BlockedPlace`s (AppState only) and writes the shared code first (merge order 0018 → 0019 → 0020); AC-3/4/13. DTO: SPEC-0020 owns `StorageScanDto`, builder, `rescan_storage`, fixtures, wording; §3.11 reduced to scanner-side `ScanState` (`last_attempt_unix`, `last_failed`, per-path bytes); ids aligned (`deviceBackups`, `mailMessages`), snapshots a field. Agent checks force denial (`FAKE_FDA=denied` honoured on real home, `open -n`, abort on `fullDiskAccess=true`/`probed=Granted`). Rescan race: flag set in the decision lock, channel drained after each scan, AC-9 double-call case. Low Power deferral capped at 72 h, `hot` = `matches!(Serious \| Critical)`, AC-8. AC-13 lists ids; AC-14 uses `du -skx` per category set | Independent review findings (1 blocker, 3 major, 4 minor) |
| 2026-12-20 | Cross-spec consistency pass (M5/M6) | Probe named `privacy::fda::probe` in `privacy/fda.rs` (SPEC-0019 owns it; this PR writes it first), `access_context` builds the scan context, AC-3 grep reads "no probe, gate or path list under `storage_scan/`"; `gate` blocks `.Trash`, Mail, Messages and MobileSync without FDA before any syscall (§3.4 table, §3.6, AC-3, AC-4, §6); `BlockedPlace` is SPEC-0019's `{ category, part, root, reason }`, one per `(category, part)`, roots only via `classify_root_errno`; errors or non-`Open` verdicts below a root only add `unreadable_dirs`; `blocked_dirs` and the 1 000 cap dropped (§3.3, §3.5, §3.7, §3.9 JSON, §3.11, AC-4, AC-7); Caches EPERM note rewritten; `BREATHBAR_FAKE_FDA` rules cited from SPEC-0019 §3.4/AC-21 (§3.10); `scanNodeModules` owned by SPEC-0019 §3.7 (§2, §3.4, §3.5, §3.10); `rescan_storage` defined by SPEC-0020, settings hooks call `request_rescan(AccessChanged)` (§3.8) | Verified cross-spec findings (probe ownership, blocked-place granularity, FDA-only roots, debug override, node_modules opt-in owner, rescan command owner) |
| 2026-12-20 | Implementation: §7, §8; media-cache `Skip` rows (SPEC-0019 §3.3) | AC-12/AC-13 bundle run raised a `kTCCServiceMediaLibrary` prompt while walking `~/Library/Caches` |
| 2026-12-20 | Code review fixes | §3.5: directories and roots are opened relative to the home fd with `O_NOFOLLOW_ANY` (no symlink in any component below the home; `ELOOP` → absent root or unreadable dir); `lstat` of roots replaced by `openat` + `fstat`; `*DeviceSupport` listing and FDA probe use the same no-follow open; §8 | Review finding: a symlinked ancestor of a catalog root was followed and walked on another volume |
| 2026-12-20 | Rebased onto SPEC-0013: `cache::save` uses `atomic_file::write_atomic`; §8 | The §8 deviation said to switch once SPEC-0013 merged |
| 2026-12-21 | §7 AC-13 row: points at SPEC-0024 AC-10's signed-bundle scan and lists what is still needed | Docs refresh: the row still said no project certificate existed |
