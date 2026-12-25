# Storage scanning (milestone M5)

Design notes for FR-40…FR-42. The scanner is
[SPEC-0018](../specs/SPEC-0018-category-scanner.md) (implemented: `src-tauri/src/storage_scan/`,
path policy in `src-tauri/src/privacy/gate.rs`, owned by
[SPEC-0019](../specs/SPEC-0019-full-disk-access.md)); this page fixes the constraints.

## Categories

As implemented (`storage_scan/catalog.rs`); the authoritative catalog is
[SPEC-0018](../specs/SPEC-0018-category-scanner.md) §3.4.

| Category | Path(s) | Notes |
| --- | --- | --- |
| Trash | `~/.Trash` | Needs Full Disk Access |
| Downloads | `~/Downloads` | Opt-in, off by default (`scanDownloads`, SPEC-0019 §3.7, FR-40); turning it on causes the one TCC prompt (`NSDownloadsFolderUsageDescription`) |
| App caches | `~/Library/Caches` | Generally safe to clear; Apple media caches skipped (below) |
| Xcode | `~/Library/Developer/Xcode/{DerivedData,Archives}`, every `*DeviceSupport` folder under `~/Library/Developer/Xcode`, `~/Library/Developer/CoreSimulator/{Devices,Caches}` | Often tens of GB |
| Package caches | npm `~/.npm`, Yarn `~/Library/Caches/Yarn`, pnpm `~/Library/pnpm/store`, Bun `~/.bun/install/cache`, cargo `~/.cargo/{registry,git}`, Gradle `~/.gradle/{caches,wrapper/dists}`, Maven `~/.m2/repository`, pip `~/Library/Caches/pip`, Go `~/go/pkg/mod`, Homebrew `~/Library/Caches/Homebrew`, CocoaPods `~/Library/Caches/CocoaPods` | |
| Docker | `~/Library/Containers/com.docker.docker/Data/vms` | Walked as a directory; sparse disk image counted by allocated size |
| iPhone/iPad backups | `~/Library/Application Support/MobileSync/Backup` | Needs Full Disk Access |
| Mail / Messages attachments | `~/Library/Mail`, `~/Library/Messages/Attachments` | Needs Full Disk Access |
| `node_modules` | bounded search under `~` (skip `~/Library`), depth limit | Opt-in (`scanNodeModules`) |
| Local Time Machine snapshots | `tmutil listlocalsnapshots /` | Count only (`localSnapshots`), no size; the panel does not list it, its space is in "Outros" (SPEC-0025) |

## Rules

- **Allocated size**, not logical size: sum `st_blocks × 512` (sparse files).
- `lstat` (don't follow symlinks), stay on the same device (`st_dev`), count hard
  links once (`dev + ino` set). APFS clones are counted twice — same as Finder.
- **Never descend** into `~/Library/CloudStorage`, `~/Library/Mobile Documents`
  (may trigger iCloud downloads; evicted files report 0), network, external or
  Time Machine volumes.
- Do not scan Desktop / Documents / iCloud Drive unless the user opts in (each
  triggers a TCC prompt).
- Run at `QOS_CLASS_BACKGROUND`, with a time budget; cache results with a timestamp;
  re-scan daily or on demand.
- Read metadata with `getattrlistbulk` (one syscall per batch of entries, no
  `lstat` per file); never descend a directory whose `ATTR_DIR_MOUNTSTATUS` marks
  a mount point or trigger (`ATTR_CMN_DEVID` alone misses mount points).
- Never touch the Apple media caches under `~/Library/Caches` (`com.apple.Music`,
  `com.apple.iTunesCloud`, `com.apple.TV`, …): walking them raised a Media &
  Apple Music (`kTCCServiceMediaLibrary`) prompt (2026-12-20).
- Unreadable locations (EPERM) are **reported**, not hidden: "N places I can't see".

## Full Disk Access

- Optional. Core features (memory, CPU, free space) work without it.
- Detection: try to open a TCC-protected path such as `~/Library/Safari`; there is no
  API.
- Deep link: `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`
  (verified by SPEC-0019; `system_links.rs`).
- TCC grants are tied to the code signature: builds signed with the project's
  self-signed certificate should keep the grant across updates; ad-hoc builds do
  not ([ADR-0011](decisions/0011-free-distribution-self-signed.md)). In
  `tauri dev`, access is attributed to the terminal — test with signed builds.

## Actions

v1 (M5) only **shows** items (sizes, "Show in Finder", link to System Settings ›
Storage). "Show in Finder" (SPEC-0020) takes a category id, never a path: Rust
reveals only that category's paths from the latest good scan, each gated by
`privacy::gate` on a fresh access context before any `lstat`, no symlinks,
under the home, at most 3 Finder windows; it never opens a file with an app,
moves or deletes anything. "Verificar de novo" runs the same configured scan. Destructive cleanups are P2 (FR-34): always move to Trash with
`NSFileManager trashItemAtURL` or use the official tool (`xcrun simctl delete
unavailable`), always confirmed.

## Windows and Linux

[SPEC-0034](../specs/SPEC-0034-windows-linux-storage.md). The scan logic, the budgets and the
daily rhythm are the same; everything above about macOS stays. What only a real computer
can show is still open ([test page](../test-preview.md)).

| Part | Windows | Linux |
| --- | --- | --- |
| Reader | `storage_scan/reader_windows.rs`: `NtCreateFile` with `OBJ_DONT_REPARSE`, then one listing with sizes, read by the pure `parse_windows.rs` | `storage_scan/reader_linux.rs`: `openat2` with `NO_SYMLINKS`, `NO_XDEV` and `BENEATH`, then `getdents64` and `statx` |
| Cloud files | A folder with a cloud mark is closed unread. The marks are visible only on a thread in "expose placeholders" mode; without it nothing is scanned | Cloud folders are FUSE mounts, and mounts are refused |
| Places | `catalog_windows.rs` | `catalog_linux.rs` |
| Priority | background mode of the thread | `SCHED_IDLE` and the idle disk class |
| Opening things | `links_windows.rs` | `links_linux.rs`, `links_rules.rs` |

Rules:

- **No path is opened again without the protection.** A system that cannot refuse links
  measures nothing.
- **The gate refuses by default** (`privacy/gate_other.rs`). It opens the user's own folders,
  minus Desktop, Documents, Pictures, Music, Videos and OneDrive, and a short list of system
  places. A new place outside the home goes into the catalog **and** into that list; a test
  compares the two.
- **Where the folders are** comes from the system once per run (`privacy/bases.rs`), because
  they can be moved or have translated names. Their links are followed by hand, by their text
  (`privacy/resolve.rs`): a path to another computer, another mount or a cloud folder is never
  touched, not even to resolve it. Do not use `canonicalize` there.
- **A fixture home has no system places**, so a test never reads the computer's own.
- **No file is ever opened**, only folders. On Windows the listing does not say which files
  are hard links; doubles are removed only in `node_modules`, `pnpm`, `.bun` and an old or
  waiting Windows. It also has the size of a file from the last time that it was closed; for
  the disks of virtual machines (`*.vhdx`) the system is asked by name for the size of now.
- **A place that does not open gives no row**, and one `debug` line with the category and the
  code. The Docker folder of Linux is the one exception: it is listed as "needs
  administrator rights".
