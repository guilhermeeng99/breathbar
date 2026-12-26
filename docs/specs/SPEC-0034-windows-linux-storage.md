# SPEC-0034: Windows and Linux, storage scan and system links

| Field | Value |
| --- | --- |
| Status | Implemented (real computers open). Approved in autonomous mode on 2026-12-25 |
| Milestone | M7 |
| Requirements | FR-16, FR-17, FR-18, FR-33, FR-40, FR-67, FR-68, NFR-1, NFR-4, NFR-11, NFR-12 |
| Related ADRs | ADR-0012, ADR-0005 |
| Depends on | SPEC-0030 (frame), SPEC-0031 (disk sample, heat, power), SPEC-0018, SPEC-0019, SPEC-0020 (the macOS scan, gate and list) |
| Branch / PR | [76](https://github.com/guilhermeeng99/breathbar/pull/76), step 7 of [SPEC-0030](SPEC-0030-windows-and-linux-foundation.md) §3.8 |
| Created / Done | 2026-12-25 / |

## 1. Summary

The Storage card lists what takes the most space on Windows and Linux too, each row can
be shown in the file manager, and the two footer buttons open the system's own tools.
The scan logic, budgets, daily rhythm and list are those of macOS. New are how a folder
is read, which places are looked at, and how other programs are opened. The scan only
reads sizes; it never changes a file.

## 2. Scope

**In scope:** a folder reader for each system; the places, the path gate and the two
switches; the scan thread (idle priority, CPU clock, awake clock); "Show in …", Task
Manager, Windows Settings, the Linux tools and the project page.

**Out of scope**
- The disk figure, its levels and the forecast (SPEC-0031); any cleaning (FR-34).
- Other drives, moved caches (`CARGO_HOME`, a moved Docker disk), WSL disks in a folder
  of the user's choice.
- Snapshots: they need administrator rights, so `local_snapshots()` answers `None`.

## 3. Design

### 3.1 Crates

| System | Crate | Features used here | Why |
| --- | --- | --- | --- |
| Windows | `windows` 0.62.2 | `Wdk_Foundation`, `Wdk_Storage_FileSystem`, `Win32_Foundation`, `Win32_Security`, `Win32_Storage_FileSystem`, `Win32_System_Com`, `Win32_System_IO`, `Win32_System_Registry`, `Win32_System_Threading`, `Win32_System_WindowsProgramming`, `Win32_UI_Shell`, `Win32_UI_Shell_Common`, `Win32_UI_WindowsAndMessaging` | reader, priority, shell |
| Windows | `windows-registry` 0.101 | – | WSL disk folders |
| Linux | `rustix` 1.1 | `fs` | `openat2`, `statx`, `getdents64`, `fstatfs` with no `unsafe` of ours |
| Linux | `gio` 0.22, `libc` 0.2.192 | – | file manager and apps; scheduling calls that `rustix` lacks |
| both | `dirs` 7 | – | XDG folders and their translated names; on Windows, the folders of the memory section (SPEC-0032) |

All are in `Cargo.lock` and already linked on that system through Tauri; `rustix` and
`dirs` become direct dependencies. The Windows and Linux calls named below were
type-checked from a Mac in a scratch crate on 2026-12-25. None was run.

### 3.2 Edits in files that macOS compiles

The pure moves among them are in step 2 of SPEC-0030 §3.8, the rest is in this spec's pull
request. macOS behaves the same. Two of
them add to the list of shared changes in SPEC-0030 §3.4: the four category ids (never
produced on macOS) and `AccessDto.links` (absent from its JSON).

| File in `src-tauri/src` | Edit |
| --- | --- |
| `storage_scan/parse.rs` → new `entry.rs` | `Kind` and `Entry` move; `parse.rs` re-exports them and becomes macOS only. `entry.rs` also has `MOUNT_POINT = 0x1`, `TRIGGER = 0x2`, `DATALESS = 0x4000_0000`; a macOS test compares them with `libc::DIR_MNTSTATUS_MNTPOINT` and the two constants of `parse.rs` |
| `storage_scan/{tally,node_modules}.rs` | Use those three names. `SKIP_TOP` gets one list per system (§3.6). The search asks `privacy::search_gate` |
| `storage_scan/walk.rs` | `cfg(macos)` on `DirReader` and `device_support_dirs`, `cfg(unix)` on `thread_cpu` and `child`. New `DirReader::root_dev(&mut self, &Path) -> Result<u32, i32>` (today's `stat_dir` plus the "is a directory" test, `ENOTDIR` if not), called by `check_root`. The errno list there becomes `privacy::root_is_absent(errno, root)`. `Instant` in `Budget` is imported as `Awake`. New `expand(io, ctx, root) -> Vec<PathBuf>`: on macOS the `*DeviceSupport` folders |
| `storage_scan/catalog.rs` | `cfg(macos)` on `CATALOG`, `XCODE_DIR` and `DeviceSupportGlob`. `Root` gets three variants (§3.5), compiled off macOS and in tests. New `path_of(&Root, home) -> Option<PathBuf>` replaces two equal matches; new `anchor(&Root, home) -> Option<PathBuf>` is the path shown for a blocked root |
| `storage_scan/{run,cache}.rs` | Their matches on `Root` call `path_of`, `anchor` and `expand` |
| `storage_scan/mod.rs`, `panel_dto/storage_scan.rs` | Four category ids at the end of each enum, three part ids (§3.5) |
| `storage_scan/{worker,snapshots}.rs` | `cfg`; the calls of §3.7; the cache folder |
| `privacy/gate.rs`, `fda.rs`, `hooks.rs` | New `root_is_absent` (`ENOENT`, `ENOTDIR`, `ELOOP`), `search_gate` (= `gate`), `inside(path, ctx)` (= below the home) and `fda::DENIED` (= `libc::EPERM`, used in `hooks.rs`) |
| `panel_dto/storage.rs` | `display_path` uses `to_string_lossy` (same text). `AccessDto` gets `links: Option<LinksDto>` with `serde(default, skip_serializing_if = "Option::is_none")`; `None` on macOS and Windows |
| `storage_actions/*`, `system_links.rs` | `cfg`; `starts_with(home)` becomes `privacy::inside`; `dot_named` is always false on Windows |

### 3.3 New files

| Folder | Files |
| --- | --- |
| `storage_scan/` | `reader_{windows,linux}.rs` (module `reader`: `DirReader` with `new(home)`, `root_dev`, `read` and the test field `attempted`, as on macOS); `parse_windows.rs` (pure); `os_{windows,linux}.rs` (module `os`, §3.7); `catalog_{windows,linux}.rs` (each `pub const CATALOG: &[Unit]`) |
| `privacy/` | `bases.rs`, `resolve.rs` (pure), `gate_other.rs`, `fda_other.rs` for both systems; `bases_{windows,linux}.rs`; `nofollow_{windows,linux}.rs` with the two functions of `nofollow.rs` (`OwnedHandle` on Windows, `OwnedFd` on Linux), and what else asks about a path without following it |
| `src/` | `links_{windows,linux}.rs` (module `links`); `links_rules.rs` (pure, for Linux) |

`parse_windows`, both catalogs, `bases`, `resolve`, `gate_other` and `links_rules` are
also compiled for tests on macOS.

### 3.4 Opening and reading a folder

| Step | Windows | Linux |
| --- | --- | --- |
| `open_home(home)`, once per scan | The root of the home's drive (`C:\`), with `std::fs::OpenOptions`: access `FILE_READ_ATTRIBUTES \| SYNCHRONIZE`, all share modes, `FILE_FLAG_BACKUP_SEMANTICS` | `openat2(CWD, home, …)`, flags `RDONLY \| DIRECTORY \| NONBLOCK \| CLOEXEC`, resolve `NO_SYMLINKS \| NO_MAGICLINKS`. `/var` is opened the same way, as a second base |
| Refuse a remote base | `GetDriveTypeW` must say `DRIVE_FIXED` | `fstatfs` must not say NFS, SMB, CIFS, 9P, FUSE, AFS, Ceph or autofs |
| `open_dir_below(base_fd, base, path)` | `NtCreateFile` with that handle as `RootDirectory`, the path after `C:\` as a counted UTF-16 name, and `OBJ_CASE_INSENSITIVE \| OBJ_DONT_REPARSE`. Access `FILE_LIST_DIRECTORY \| FILE_READ_ATTRIBUTES \| SYNCHRONIZE`; options `FILE_DIRECTORY_FILE \| FILE_SYNCHRONOUS_IO_NONALERT \| FILE_OPEN_FOR_BACKUP_INTENT \| FILE_OPEN_REPARSE_POINT` | `openat2` relative to that fd, same flags, resolve `BENEATH \| NO_XDEV \| NO_SYMLINKS \| NO_MAGICLINKS`. The kernel refuses links (`ELOOP`) and mounts (`EXDEV`) in every part of the path. A place of the catalog is first checked one name after the other (below) |
| After the open | `GetFileInformationByHandleEx(FileAttributeTagInfo)`. A folder with `REPARSE_POINT`, `RECALL_ON_DATA_ACCESS` or `OFFLINE` is closed unread, with error 4395: listing a cloud folder can already contact its server. `RECALL_ON_OPEN` is not asked here: of an open folder, that bit means "has extended attributes" | – |
| Error code | `RtlNtStatusToDosError` | errno |
| `read` | `GetFileInformationByHandleEx(FileIdExtdDirectoryInfo)` until `ERROR_NO_MORE_FILES`, into one reused `Vec<u64>` of 256 KiB (the macOS size; `u64` for the 8-byte alignment). No file is ever opened. For a file named `*.vhdx`, `NtQueryInformationByName(FileStatInformation)` gives the size of now (below) | `RawDir` with one reused 64 KiB buffer, then for files and folders `statx(fd, name, SYMLINK_NOFOLLOW \| NO_AUTOMOUNT \| STATX_DONT_SYNC, TYPE \| NLINK \| INO \| BLOCKS)`. `ENOENT` (just deleted) is skipped; another error goes to `Entry.error` |

- **There is no fallback.** If the system refuses `OBJ_DONT_REPARSE`, or has no
  `openat2` (Linux before 5.6, older than our targets), the place is not measured and
  one line is logged. We never open again without the protection.
- **Never pass a drive letter to `NtCreateFile`.** `C:` is itself a link for the kernel,
  so the flag would refuse every path and the scan would look empty.
- **Linux, no `NOFOLLOW`.** With that flag the kernel stops at a link that is the last name
  and then answers `ENOTDIR`, like for a file. `NO_SYMLINKS` alone refuses it with `ELOOP`.
- **Linux, automount folders.** Before Linux 6.18 a walk *through* an automount folder first
  mounts it, and only then `NO_XDEV` refuses it. So `root_dev` asks for each name of the path
  with `O_PATH | NOFOLLOW`, which mounts nothing, before it opens the place. Folders found in
  a listing need no such check: the listing says what is a mount.
- **Windows, disks of virtual machines** (WSL, Docker). A listing has the size of a file from
  the last time that it was closed, and these are open for days. `NtQueryInformationByName`
  (Windows 10 1709 and later) answers for a name, relative to the drive and with
  `OBJ_DONT_REPARSE`, and gives no handle. If it fails, the size of the listing counts. Other
  files that are in use can show an older size.
- The Windows parser is pure and checks every offset:
  `parse(buf: &[u8], linked: bool, f: impl FnMut(&Entry)) -> Result<(), ParseError>`. A
  `const` assertion compares its offsets with `offset_of!(FILE_ID_EXTD_DIR_INFO, …)`:
  allocation size 48, attributes 56, name length 60, size of the extended attributes 64,
  tag 68, id 72, name 88.

| `Entry` | Windows | Linux |
| --- | --- | --- |
| `kind` | Reparse point: `Symlink` if it is a directory or its tag has the bit `0x2000_0000`. Else `Dir` or `File`. `.` and `..` are dropped | from `d_type`, or `statx` when that is unknown |
| `alloc` | `AllocationSize`. It can be 0 or too low for compressed files; we accept showing less | `stx_blocks × 512` |
| `ino`, `dev` | low half XOR high half of the 128-bit id; 0 | from `statx`; `(major << 20) \| minor`, which fits the `u32` |
| `mount_status` | 0 (mounted volumes are reparse points) | `MOUNT_POINT` with `STATX_ATTR_MOUNT_ROOT`, `TRIGGER` with `STATX_ATTR_AUTOMOUNT` |
| `flags` | `DATALESS` with `OFFLINE`, `RECALL_ON_DATA_ACCESS` or `RECALL_ON_OPEN`; the last one not if the entry has extended attributes and is no reparse point | 0 |
| `links` | 2 ("maybe linked") below a folder named `node_modules`, `pnpm`, `.bun`, `Windows.old` or `$WINDOWS.~BT`, else 1 | from `statx` |
| `name` | UTF-8. If it is not valid UTF-16 or has a NUL: a folder gets `error = 1` and is not entered, a file still counts | the bytes |

- Windows: the listing has no link count, and asking for it would mean opening every
  file. Hard links are normal in those five folders (in a whole Windows, most of `System32`
  is a second name of a file in `WinSxS`), so there the existing `(dev, ino)` set removes
  the doubles. Elsewhere a file with two names counts twice.
- btrfs: a subvolume below a root has another device and is not entered, so snapshots
  are not counted. Sizes are before compression and shared blocks count twice, so totals
  can be too high.
- Linux needs one system call per entry, more than macOS. The 60 s CPU cap bounds it;
  the real cost is not measured (AC-14).

### 3.5 Places

```rust
// privacy/bases.rs
pub enum Style { Windows, Linux }   // separators, case rule, folder layout
pub enum Base { Home, Cache, Data, Local, Roaming, ProgramData, System, Downloads }
pub struct Bases { /* style, home, an Option<PathBuf> per other base, never: Vec<PathBuf> */ }
impl Bases {
    pub fn of(home: &Path) -> Cow<'static, Bases>;     // real home: resolved once per run
    pub fn layout(style: Style, home: &Path) -> Bases; // default folders: fixtures, tests
    pub fn join(&self, base: Base, rel: &str) -> Option<PathBuf>;     // rel uses '/'
    pub fn wsl_disk(&self, base_path: &str) -> Option<PathBuf>;       // the rule below
}
pub fn real_home() -> Option<PathBuf>;                 // canonical, without `\\?\`
```

| Base | Windows | Linux |
| --- | --- | --- |
| `Local`, `Roaming`; `Cache`, `Data` | the first two, from `SHGetKnownFolderPath` | the last two, from `dirs`, only if below the home |
| `Downloads` | the same call; without an answer `<home>/Downloads` | from `dirs`; without an answer the same; only if below the home |
| `ProgramData`, `System` | from their variables; `System` is `C:\` | `System` is `/var`, only if on the home's file system: same `st_dev`, or both btrfs with the same `f_blocks` (Fedora has them in two subvolumes) |
| `never` | Desktop, Documents, Pictures, Music, Videos, Public, Templates from the same call; `<home>/Desktop`, `<home>/Documents`; the folders in `OneDrive`, `OneDriveConsumer`, `OneDriveCommercial` | the same from `dirs`, without OneDrive |

A user folder may itself be a link, so `resolve::resolve` finds where each one really is. It
follows the links by hand, by their text: `canonicalize` would follow them wherever they lead,
at every start, and that can mount the folder of another computer or wait for a server that is
off. It asks for one name after the other and never looks at a place outside:

| | Windows | Linux |
| --- | --- | --- |
| At the start | the known folders with `KF_FLAG_DONT_VERIFY`: without it the system looks whether each one is there, also on a server. The process list (SPEC-0032 §3.5) uses the same call | the home itself is made canonical: the session already uses it |
| Inside means | on the drive of Windows, and not in a OneDrive folder of the three variables | in the home (with `$HOME` as a second name of it) and on its mount |
| What is at a place | the link itself (`symlink_metadata`, `read_link`), junctions too | `openat2` with `PATH \| NOFOLLOW` and `BENEATH \| NO_XDEV`, then `readlinkat` |
| At the end | `GetFinalPathNameByHandleW` for the spelling of the disk, on a handle without access | – |

A base that does not exist, or is not inside, is `None`: its places give no row. Of a `never`
folder the name counts in any case, and where it leads if that is inside. A Downloads that is
`None` puts its name into `never`: no switch could guard it. A variable of OneDrive that is no
path, or a folder that holds the home, is ignored: an empty one would close the drive. A home
on another drive than Windows gives no scan (`real_home()` is `None`), because the card
shows the Windows drive (SPEC-0031). A `never` or `Downloads` that is the home, or
contains it, is dropped.

`Root` off macOS: `In(Base, rel)`; `Each(Base, parent, child)`, which is `child` inside
every real directory of `parent` (one level, sorted; an empty string is the folder
itself); `WslDisks`. A root that is not there gives no row. In the tables `H` is the
home.

**Windows** (`L` = `Local`, `R` = `Roaming`, `P` = `ProgramData`)

| Category | Places |
| --- | --- |
| `trash` | `Each(System, "$Recycle.Bin", "")`: other users' folders refuse and are left out |
| `downloads` | `Downloads` |
| `appCaches` | `L/Temp`; `Cache`, `Code Cache` and `Service Worker/CacheStorage` in each folder of `L/Google/Chrome/User Data`, `L/Microsoft/Edge/User Data` and `L/BraveSoftware/Brave-Browser/User Data`; `cache2` in each of `L/Mozilla/Firefox/Profiles`; `Cache` and `Code Cache` in each folder of `R`; `L/Microsoft/Windows/INetCache`, `L/D3DSCache`, `L/NVIDIA/DXCache`, `L/CrashDumps` |
| `systemUpdates` | `Windows/SoftwareDistribution/Download`, `Windows.old`, `$WINDOWS.~BT` on `C:\` |
| `packageCaches` | npm `L/npm-cache`; yarn `L/Yarn/Cache`; pnpm `L/pnpm/store`; bun `H/.bun/install/cache`; cargo `H/.cargo/registry`, `H/.cargo/git`; gradle `H/.gradle/caches`, `H/.gradle/wrapper/dists`; maven `H/.m2/repository`; pip `L/pip/Cache`; uv `L/uv/cache`; go `H/go/pkg/mod`, `L/go-build`; nuget `H/.nuget/packages`, `L/NuGet/v3-cache`; visualStudio `P/Microsoft/VisualStudio/Packages` |
| `docker` | `L/Docker/wsl`, `L/Docker/vm-data`, `P/DockerDesktop/vm-data` |
| `wsl` | `WslDisks`: from `os::wsl_base_paths()`, the `BasePath` of each key in `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss`, only if it is `L\Packages\<x>\LocalState` or `L\wsl\<x>`. This leaves out Docker's own entries and never walks a folder the user chose |
| `deviceBackups` | `H/Apple/MobileSync/Backup`, `R/Apple Computer/MobileSync/Backup` |
| `nodeModules` | the search of §3.6 |

**Linux** (`C` = `Cache`, `D` = `Data`, `V` = `/var`)

| Category | Places |
| --- | --- |
| `trash`, `downloads` | `D/Trash`; `Downloads` |
| `appCaches` | `C` without the package caches below it (the existing carve-out rule); `cache` in each folder of `H/.var/app`; `common/.cache` in each folder of `H/snap` |
| `sandboxedApps` | `V/lib/flatpak`, `D/flatpak`, `V/lib/snapd/snaps` |
| `systemUpdates` | `V/cache/apt/archives`, `V/cache/dnf`, `V/cache/libdnf5`, `V/cache/pacman/pkg` |
| `systemLogs` | `V/log/journal`, `V/lib/systemd/coredump` |
| `packageCaches` | npm `H/.npm`; yarn `C/yarn`; pnpm `D/pnpm/store`; pip `C/pip`; uv `C/uv`; go `H/go/pkg/mod`; nuget `H/.nuget/packages`, `D/NuGet/v3-cache`; bun, cargo, gradle and maven as on Windows |
| `docker` | `V/lib/docker`, `D/docker`, `H/.docker/desktop/vms/0/data`, `D/containers/storage` |
| `nodeModules` | the search of §3.6 |

New ids: categories `systemUpdates`, `wsl`, `sandboxedApps`, `systemLogs`; parts
`nuget`, `uv`, `visualStudio`. They only add, so the cache version stays 1, and macOS
never produces them. `docker_installed` answers `true`: without Docker the folder is
missing. Believed, not found in a document: the Edge, Brave and Electron paths,
`CacheStorage`, `INetCache`, the shader caches, Yarn, `go-build`, `dnf`, core dumps. A
wrong path only means a missing row, so AC-13 asks a person to look.

### 3.6 The gate, the switches and places that do not open

`gate_other::gate(path, ctx)` is pure and refuses by default. In this order:

1. Not absolute, a `.` or `..` part, or on Windows not `X:\…` → `Skip`.
2. Below an entry of `never` → `Skip`.
3. Below `Downloads` → `Open` with the switch on, else `Blocked(DownloadsNotAllowed)`.
4. Below the home, `Cache`, `Data`, `Local` or `Roaming` → `Open`.
5. Below one of the `System` and `ProgramData` places of §3.5 → `Open`. That list is in
   this file; a test checks that it covers both catalogs.
6. Anything else → `Skip`.

Parts are compared one by one, on Windows without ASCII case, on Linux exactly. `inside`
means "not `Skip`". `search_gate` is `gate`, but `Skip` below `Downloads`, so nothing
counts twice.

| Case | What happens |
| --- | --- |
| Access probe | `fda_other::probe` answers `Granted` and `RealOpener.open_dir` answers `Ok(())`; neither touches a file. So the Full Disk Access steps, the "awaiting" text and the relaunch button never appear |
| Downloads | As on macOS: off at first, listed in "Places I can't see" with an **Allow** button, and a switch in Settings. Allowing it starts a scan at once. There is no system prompt, so `DownloadsDenied` is never produced and the notes change (§3.8) |
| `node_modules` | Same switch, 6 levels, 200 000 folders. `SKIP_TOP` on Windows: `AppData`, `Desktop`, `Documents`, `Downloads`, `Pictures`, `Music`, `Videos`, `Saved Games`, `Contacts`, `Links`, `Searches`, `Favorites`, `3D Objects`, `OneDrive`. On Linux: `snap`, `Desktop`, `Documents`, `Downloads`, `Pictures`, `Music`, `Videos`, `Public`, `Templates`. The gate refuses the same folders under translated names |
| A root that does not open | Left out, whatever the error (`root_is_absent` is true). One `debug` line has the category and the code, not the path |
| `EACCES` or `EPERM` on `/var/lib/docker` | The one exception, because it is often large and only root can read it. `classify_root_errno` answers `System`, and the existing "Places I can't see" list shows it: two texts, no new interface |
| A folder below a root that does not open | Counts in `unreadable_dirs`, so the row says "at least", as on macOS. Expect it for `apt/archives` (its `partial` folder is private) and for container storage |

The source tests in `storage_scan/tests.rs` stay as strict. New files there must not
contain `Desktop"`, `"Documents`, `CloudStorage`, `fn gate` or `fn probe`: write
`"DockerDesktop/vm-data"` as one string, and keep `never` in `privacy/`.

### 3.7 The scan thread and the cache

| Function | Windows | Linux |
| --- | --- | --- |
| `set_background_qos() -> i32` | `SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN)`: lower CPU, disk and memory priority, this thread only | `sched_setscheduler(0, SCHED_IDLE)`, then `syscall(SYS_ioprio_set, 1, 0, 3 << 13)` (idle class); neither needs rights |
| `forbid_materialisation() -> i32` | `RtlSetThreadPlaceholderCompatibilityMode(2)`, so cloud attributes are visible. It returns the previous mode: 0 or more gives 0, a negative value is returned as it is | 0: cloud folders are FUSE mounts, refused above |
| `thread_cpu() -> Duration` | `GetThreadTimes`, kernel + user | unchanged |
| `Awake` (`now`, `elapsed`) | `QueryUnbiasedInterruptTime`, through the function of SPEC-0031 §3.7: `Instant` counts sleep there and would end a scan as partial | `Instant` |

A failure is logged once and the scan goes on, with one exception: if
`forbid_materialisation` fails on Windows, no scan runs in this session and the log says so,
because the cloud attributes would be hidden and §3.4 could list a cloud folder. The warning
text of the worker gets a `cfg`; the macOS text stays. On Linux the idle disk class works only
with the `bfq` and `mq-deadline` schedulers. All budgets of SPEC-0018 §3.7 stay. Heat
that cannot be read must arrive as `Nominal` (SPEC-0031), or the daily scan would never
run.

The cache file keeps its name, format and version. On Windows it is in
`app_local_data_dir()`, on Linux in `app_data_dir()` (`local_state_dir`, SPEC-0030 §3.6). It has ids and sizes, no path.

### 3.8 Links, texts and React

The command names, `build.rs` and `capabilities/` do not change. Off macOS:

- `open_activity_monitor`, `open_system_settings` and `reveal_in_finder` are `async`
  (`cfg_attr` with `tauri::command(async)`, checked to compile), so waiting does not
  freeze the panel.
- `on_main_sync` keeps its name and signature, but runs the closure on a new thread and
  waits 5 s (macOS: 2 s), because a closed file manager must start first.
- The two privacy panes answer `NotOpened`. `links` exports `open_url(&str)`,
  `open_system_monitor()`, `open_storage()` and `show(&RevealPlan)`, all `-> bool`.
  `open_url` takes only constants of ours: the project page and, for SPEC-0035,
  `ms-settings:startupapps`.

| Action | Windows | Linux |
| --- | --- | --- |
| How | `ShellExecuteExW`, verb `open`, `SEE_MASK_NOASYNC \| SEE_MASK_FLAG_NO_UI`, after `CoInitializeEx` (apartment, no DDE) on that thread, balanced on every return | `gio::AppInfo::all()`, searched by id; the first one installed is launched. If `XDG_CURRENT_DESKTOP` contains `KDE`, the `org.kde.` ids come first |
| System monitor | `%SystemRoot%\System32\Taskmgr.exe`. Not `std::process::Command`, which cannot start a program that asks to be elevated | `org.gnome.SystemMonitor`, `gnome-system-monitor`, `org.kde.plasma-systemmonitor`, `xfce4-taskmanager`, `mate-system-monitor`, `net.nokyan.Resources`, `org.kde.ksysguard` (each with `.desktop`) |
| Storage | `ms-settings:storagesense` | `org.gnome.baobab`, `org.kde.filelight`. We found no storage settings page to open on GNOME or KDE. GNOME Disks is not used: it formats drives and does not show usage. With neither tool the button is not shown |
| `show` | one `SHOpenFolderAndSelectItems` per parent folder | `org.freedesktop.FileManager1` on the session bus with `gio`: `ShowItems` for `select`, `ShowFolders` for `open_folders`, 4 s timeout. Without that service, `launch_default_for_uri` on the folder |
| `show`, trash | `shell:RecycleBinFolder` | `ShowFolders` with `trash:///`: the file manager knows that address, while `gio` needs a module of GNOME for it, which can be missing on KDE and seldom loads in our AppImage. Without the service, `launch_default_for_uri`, and at last `D/Trash/files` as a folder |
| Project page | the address, same call | `gio::AppInfo::launch_default_for_uri` |

- Linux: `links::detect() -> LinksDto { system_monitor: bool, disk_tool: bool }` runs
  once, when the scanner thread starts, into `AccessState.links`. A tool installed later
  needs a restart.
- Linux: a program started from an AppImage must not inherit its libraries.
  `links_rules::clean_env(vars, appdir) -> Vec<(String, Option<String>)>` always unsets
  `GDK_BACKEND`. With `$APPDIR` it also removes from every variable the `:` parts equal to
  or below it, unsets those left empty, and unsets `GTK_THEME`, `APPDIR`, `APPIMAGE`,
  `ARGV0` and `OWD`, which the start script of an AppImage sets. Each launch gets the result in its `gio::AppLaunchContext`.
- Linux: a program starts in the folder of the thread that starts it, and the start script of
  the AppImage puts Breathbar inside its mount, which goes away with Breathbar. So each launch
  runs on a short thread with a folder of its own (`unshare(CLONE_FS)`, which needs no
  rights): the home, or `/`. The rest of Breathbar stays, because the WebView needs that
  folder.

**React.** On Linux `FooterLinks` shows a button only when `storage.access.links` says
the tool exists; elsewhere always. `display_path` gives the full path on Windows and
`~/…` on Linux. The new rows use icons that `icons.ts` already exports: `RefreshCw`,
`HardDrive`, `AppWindow` and `History`, in the order of the table.

| New base key (never shown on macOS) | pt-BR | English |
| --- | --- | --- |
| `storage.category.systemUpdates.name` | Arquivos de atualização do sistema | System update files |
| `storage.category.wsl.name` | Linux no Windows (WSL) | Linux on Windows (WSL) |
| `storage.category.sandboxedApps.name` | Apps Flatpak e Snap | Flatpak and Snap apps |
| `storage.category.systemLogs.name` | Registros do sistema | System logs |

| Override | Windows: pt-BR / English | Linux: pt-BR / English |
| --- | --- | --- |
| `footer.activityMonitor` | Gerenciador de Tarefas / Task Manager | Monitor do sistema / System monitor |
| `footer.storageSettings` | Configurações de armazenamento / Storage settings | Uso do disco / Disk usage |
| `storage.scan.reveal` | Mostrar no Explorador de Arquivos / Show in File Explorer | Mostrar no gerenciador de arquivos / Show in file manager |
| `storage.scan.revealFailed` | Não consegui mostrar {category} no Explorador de Arquivos. Verifique de novo. / Couldn't show {category} in File Explorer. Check again. | Não consegui mostrar {category} no gerenciador de arquivos. Verifique de novo. / Couldn't show {category} in the file manager. Check again. |
| `storage.category.trash.name` | Lixeira / Recycle Bin | – |
| `storage.category.docker.name` | – | Docker e Podman / Docker and Podman |
| `storage.othersNote` | Inclui o Windows, os apps e os arquivos que não verifiquei. O valor é aproximado. / Includes Windows, apps and files I didn't check. The value is approximate. | Inclui o sistema, os apps e os arquivos que não verifiquei. O valor é aproximado. / Includes the system, apps and files I didn't check. The value is approximate. |
| `settings.storage.downloadsNote`, `access.downloadsNote` | Eu só leio tamanhos, nunca o conteúdo. / I only read sizes, never contents. | same as Windows |
| `settings.storage.nodeModulesNote` | Exceto em Área de Trabalho, Documentos e Downloads; demora mais. / Skips Desktop, Documents and Downloads; takes longer. | same as Windows |
| `access.whySystem` | never shown | Só o administrador pode ler estes lugares, e eu nunca peço essa permissão. / Only the administrator can read these places, and I never ask for that. |
| `access.reason.system` | never shown | precisa de permissão de administrador / needs administrator rights |

For the "never shown there" list of SPEC-0030 §3.5: `access.whyFda`, `access.optional`,
`access.step1` to `step3`, `access.openSettings`, `access.awaiting`, `access.relaunch`,
`access.reason.fullDiskAccess`, `access.reason.downloadsDenied`, `storage.openFailed`,
and the names of `xcode`, `mailMessages` and `localSnapshots`; on Windows also
`access.whySystem` and `access.reason.system`; on Linux also the name of
`deviceBackups`.

## 4. Acceptance criteria

"Auto" runs in CI, on the systems named ("all" is macOS, Windows and Linux). "Person" is
a check on a real computer.

- [x] AC-1 (auto, macOS): catalog, category list and `AccessDto` keys are as before, no
      new id can come from `CATALOG`, and the constants of `entry.rs` equal the
      system's.
- [x] AC-2 (auto, all): the Windows parser follows the table of §3.4; a cut or wrong
      buffer is an error, never a panic.
- [x] AC-3 (auto, Windows and Linux): a normal folder below the home opens and is
      listed, also with a path over 260 characters and an accented name.
- [x] AC-4 (auto, Windows and Linux): a junction or symbolic link is never entered: as
      the root, in the middle of its path, or inside a folder.
- [x] AC-5 (auto, Linux): `/proc` opened from `/` answers `EXDEV`; in the listing of `/`
      it is a mount point that is not entered.
- [x] AC-6 (auto, Windows and Linux): a test tree gives the allocated size of its files;
      a hard link in `node_modules` counts once; a sparse file counts what it uses
      (Linux).
- [x] AC-7 (auto, all): for both styles the gate opens every place of the catalog and
      refuses Desktop, Documents, OneDrive, another drive, `C:\`, `C:\Windows`, `/`,
      `/etc`, a relative path and one with `..`.
- [x] AC-8 (auto, Windows and Linux): with the switch off, Downloads is never opened and
      is listed as `downloadsNotAllowed`; turning it on asks for one scan. The probe is
      `Granted`; `fullDiskAccess` and `downloadsDenied` are never produced.
- [x] AC-9 (auto, Linux): a root without permission gives no row and no blocked place;
      the same error on `/var/lib/docker` gives one `system` place.
- [x] AC-10 (auto, all): no scanner, reader, `nofollow`, `storage_actions` or `links` file
      has a call that writes, deletes, moves, empties the bin, or downloads a cloud file.
- [x] AC-11 (auto, Windows and Linux): the scan thread is in background mode,
      `thread_cpu` grows with work, and a tiny budget ends the scan as `Partial`. On
      Windows, after `forbid_materialisation`, `RtlQueryThreadPlaceholderCompatibilityMode`
      answers 2; when it fails, no scan runs.
- [x] AC-12 (auto, all): the texts of §3.8 follow SPEC-0030 §3.5; the footer follows
      `links` on Linux and shows both buttons elsewhere; tool choice, `clean_env` and
      `wsl_disk` are right for a KDE desktop, an AppImage and a folder the user chose. With
      only GNOME Disks installed there is no storage button. `GTK_DATA_PREFIX=$APPDIR` and
      `GTK_THEME=Adwaita:dark` are unset, and `XDG_DATA_DIRS` keeps `/usr/share`.
- [ ] AC-13 (person: Windows 10 and 11, Ubuntu, one KDE system): the rows agree with the
      system's own tool, compared in bytes on Windows, which counts 1 GB as 1,024 MB; note which are there, above all Recycle Bin and system update
      files. Each "show in" button opens the right folder, both footer buttons open
      their tool in front, and the panel closes.
- [ ] AC-14 (person, same): the log line `scan: … done in … ms, cpu … ms` of the first
      scan is copied to §7, and the computer stays usable meanwhile.
- [ ] AC-15 (person, Windows with OneDrive "files on demand"): a scan with
      `node_modules` on downloads no cloud-only file or folder.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `storage_scan::tests::ids_serialise_as_spec_0020_names`, `access_tests::json_keys_and_values` (both unchanged), `entry::tests::constants_match_the_system` | macOS |
| AC-2 | `parse_windows::tests::{kinds_and_flags, names, bad_buffers_are_errors}` | all |
| AC-3, AC-4 | `reader_tests::{normal_folder_opens, long_and_accented_paths, links_are_never_entered}`; junctions with `cmd /c mklink /J`, which needs no rights. For the bases: `resolve::tests` (all), `bases_linux::tests`, `bases_windows::tests` | Windows, Linux |
| AC-5 | `reader_tests::mounts_are_never_entered` | Linux |
| AC-6 | `reader_tests::{tree_matches_allocated_size, hard_link_counts_once, sparse_file}` | Windows, Linux |
| AC-7 | `gate_other::tests::{catalog_places_are_open, refused_places}`, `bases::tests::bases_that_hold_the_home_are_dropped` | all |
| AC-8 | `privacy::other_tests::{probe_is_granted, downloads_needs_the_switch}` | Windows, Linux |
| AC-9 | `reader_tests::refused_root_is_left_out` (mode 000), `gate_other::tests::only_docker_is_reported` | Linux; all |
| AC-10 | `storage_scan::tests::read_only_outside_cache`, with more files and words (`SHEmptyRecycleBin`, `SHFileOperation`, `IFileOperation`, `DeleteFile`, `FILE_DELETE_ON_CLOSE`, `FileDispositionInfo`, `SetFileInformationByHandle`, `NtSetInformationFile`, `CfHydratePlaceholder`, `GENERIC_WRITE`, `unlinkat`, `OFlags::CREATE`, and what the library calls the same: `fs::rename`, `fs::write`, `fs::copy`, `set_permissions`, `.write(true)`, `MoveFile`, `SetFileAttributes`) | all |
| AC-11 | `os::tests::{background_mode_is_on, cpu_clock_moves}`, `reader_tests::tiny_budget_is_partial` | Windows, Linux |
| AC-12 | `links_rules::tests`, `bases::tests::wsl_folder_shape`; locale tests of SPEC-0030, `footer-links.test.tsx`, `storage-scan.test.ts` with the four names (Frontend job) | all |
| AC-13 to AC-15 | steps in [`docs/test-preview.md`](../test-preview.md) | no |

`parse_tests`, `nofollow_tests`, `live_tests` and the macOS catalog tests get
`cfg(macos)`; those of tally, run, cadence, cache and the reveal plan run everywhere.

## 6. Risks and open questions

- **CI has run this once, before the last changes (§7), and no person has.** `NtCreateFile`
  below a drive root with `OBJ_DONT_REPARSE` rests on one published test and on its use in
  Rust's standard library, not on a clear statement in the documentation. On the Windows of CI
  the tests of AC-3 and AC-4 passed; other versions are not proven.
- We do not know whether a normal user may list `$Recycle.Bin`, the Windows Update
  folder, `Windows.old` or `$WINDOWS.~BT`. If not, those rows never appear. CI cannot
  tell: its Windows user is an administrator. For the bin, `SHQueryRecycleBinW` is the
  way out, but our budgets cannot stop it.
- Docker users on Linux always see "Places I can't see (1)". If that annoys them, leave
  Docker out like the rest.
- If Downloads was moved to another drive, its switch does nothing visible. On Wayland a
  window we open may appear behind the others: we pass no activation token.

## 7. Verification

On 2026-12-25, on a Mac and on the Windows and Linux computers of CI. Their home folders are
those of a server: CI adds a cache folder, a trash and a Downloads folder on Linux. A first
run failed one test on Linux, `links_are_never_entered` (§8).

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | Pass | `ids_serialise_as_spec_0020_names`, `access_tests::json_keys_and_values`, `entry::tests::constants_match_the_system` |
| AC-2 | Pass | `parse_windows::tests`, 8 tests: listings built byte by byte, every cut of a good one, any wrong value in any field. The offsets are compared with the system's structure when the Windows code is type-checked; a wrong one on purpose stopped it |
| AC-3, AC-4 | Pass | `reader_tests::{normal_folder_opens, long_listings_are_complete, long_and_accented_paths, links_are_never_entered}`; `cloud_tests::{folders_marked_offline_are_never_listed, folders_with_extended_attributes_are_listed}` (Windows) |
| AC-5 | Pass | in CI, `reader_tests::mounts_are_never_entered` (Linux) |
| AC-6 | Pass | `reader_tests::{tree_matches_allocated_size, hard_link_counts_once, sparse_file}` |
| AC-7 | Pass | `gate_other::tests::{catalog_places_are_open, no_place_without_a_row, refused_places, names_follow_the_system, refuses_by_default}`, `bases::tests` |
| AC-8 | Pass | `privacy::other_tests::{probe_is_granted, downloads_needs_the_switch}` |
| AC-9 | Pass | the rule `gate_other::tests::only_docker_is_reported`; in CI `reader_tests::refused_root_is_left_out` (Linux) |
| AC-10 | Pass | `storage_scan::tests::read_only_outside_cache` reads the source of the scan, of `nofollow`, `bases`, `resolve` and the gate, of `storage_actions`, `system_links` and `links`. A `rename`, a `write` and a `remove_file` put into three of these files each made it fail |
| AC-11 | Pass | `os::tests`, `reader_tests::tiny_budget_is_partial`, `cloud_tests::a_thread_that_does_not_see_cloud_files_reads_nothing` |
| AC-12 | Pass | `links_rules::tests`, `bases::tests::wsl_folder_shape`, `footer-links.test.tsx`, `storage-scan.test.ts`; the texts in `locales/` were compared with the tables of §3.8 |
| AC-13 to AC-15 | Real computers | boxes in [`docs/test-preview.md`](../test-preview.md) |

25 parts of the rules were changed one at a time (gate, bases, parser, `Each`, tool choice,
environment). At least one test failed for 22. The other three had no test: an offset that
points into its own entry, the marks of a mount or cloud folder in `Each`, and the gate in
`Each`. They have one now, and it fails with the same change.

**With a second source, on the CI computers** (`storage_scan::live_ci`, `links::live_ci`): one
scan of the runner's home with its times; the size of each package cache against one system
call per file, within 1%; every place of the catalog and what it answers; where the user's
folders are, against the system's own way through links; on Linux a file
manager that the test plays on the session bus, which tools are installed, and the folder in
which a started program runs; on Windows the size of a disk file that is open and grows. They
print no path.

What they gave: every package cache had the same size as the second source, to the byte (up to
1.04 GB in 3,555 files). A scan took 0.7 s on Windows (6,185 folders) and
0.1 s on Linux (4,143). A disk file that was open and growing: 87.7 MB by name, where the
listing of another open file still said 0. `/var/lib/docker` was reported as a place without
access. No place was refused by mistake.

**macOS before and after:** the code that the compiler sees on macOS after `cfg`
(`-Zunpretty=expanded`, 53,645 lines, without tests) is the same byte for byte; two changes on
purpose showed up in the same comparison. The HTML of the panel is the same for 18 fixtures
in two languages. No line of `Cargo.toml`, `Cargo.lock` or `locales/` changed.
`cargo test` 609 and 636 passed, 16 ignored both times. The debug apps of `main` and of
the whole stack scanned the same made-up home: same places, same sizes. Whether a permission
prompt would show was not looked at.

**Not proven:** the time of a scan with much in the home; whether a normal user sees the bin
and the update files; OneDrive; the desktops and their file managers; automount folders and
folders of other computers, which CI does not have.

After the review, each old behaviour that has a pure rule was put back once (links that lead
out, the two meanings of `RECALL_ON_OPEN`, both Windows folders, the name of a disk file, the
second window, three forbidden calls): a test failed each time.

## 8. Implementation log

**2026-12-25.**

- **Two locks against cloud files on Windows.** The worker does not scan when the thread
  cannot see the cloud marks (§3.7). The reader asks again by itself and then opens nothing,
  so a later caller on another thread cannot forget it.
- **Second OneDrive account.** Only the first folders are in the environment. The gate also
  refuses every folder of the home whose name starts with `OneDrive`.
- **Paths on other computers.** To resolve a user folder means to ask the disk, and a server
  may not answer. A check of the text before `canonicalize` is not enough: `~/Documents` can
  be a link to an automount folder. Links are followed by hand now (§3.5).
- **An empty variable is a path that holds everything.** Compared part by part, each place is
  below an empty path. An empty `OneDrive` variable closed the whole drive to `resolve`, and
  no home was found. Such values are dropped first now (`resolve::Clouds`).
- **Downloads without a known place** (a link that leads out, a name that is not UTF-8) was a
  normal folder of the home for the gate, so its switch did not guard it. Its name is closed.
- **`RECALL_ON_OPEN` has two meanings.** Of an open folder its bit is "has extended
  attributes", like the folders that Linux on Windows makes with the option `metadata`. Such a
  local folder was refused. The bit counts only in a listing now, and there not for an entry
  with extended attributes.
- **The first run on real Linux** failed one test: a link as the last name answered `ENOTDIR`,
  because of `NOFOLLOW` (§3.4). It was not entered, but counted as "not there".
- **`Windows.old` counted twice** what `System32` and `WinSxS` share (§3.4, `links`).
- **Trash without a window on KDE and from the AppImage:** §3.8, `show`.
- **End of a listing.** Windows does not say how much it wrote. The first fields of the buffer
  are cleared before each call, so an old listing can never be read twice.
- **One log line per run** when the drive or `/var` does not open safely, not one per place.
- **No second window.** A file manager that answers late may still open. The fallback runs
  only when nobody offers the service.
- **Files:** `cloud_tests.rs`, `reader_tests.rs`, `live_ci.rs` and `links_linux_live_ci.rs` are
  tests; `bases_{windows,linux}.rs` ask the system and `bases.rs` has the rules.
- **Limits that stay.** When the budget ends before the WSL row, that row is missing instead
  of "skipped". A user folder that is a mount of its own (a second disk at `~/Downloads`)
  gives no row, like every other mount.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-25 | §3.5: for a home that is not the real one, `Bases::of` has no `System` and no `ProgramData`; `layout` still has them | A scan of a fixture tree would read the computer's own system folders |
| 2026-12-25 | §3.6, rule 1: on Windows a second `:` is refused too. Rule 2: also every folder of the home that starts with `OneDrive` | `name:stream` is another thing than a folder; a second account is not in the environment |
| 2026-12-25 | §3.3: `links_rules.rs` is compiled on Windows too, and also holds the tool lists, `choose` and `by_parent` | Both systems group the windows by folder; the choice can be tested everywhere |
| 2026-12-25 | §3.8: without an answer in 4 s, `show` reports a failure and does not open the folder in another way. The 4 s are for both calls together | Two windows; the caller waits 5 s |
| 2026-12-25 | §3.8: `clean_env` also drops empty `:` parts of the variables that it changes | An empty part means the current folder |
| 2026-12-25 | §5: the tests of the reveal plan and of `privacy` got sibling files for Windows and Linux, instead of running everywhere | They assert macOS paths |
| 2026-12-25 | §3.6: the `debug` line of a refused place is written by `run.rs`; `DirReader` has `take_refused()` for it | Only there the category is known |
| 2026-12-25 | §3.4: no `NOFOLLOW` on Linux; `root_dev` checks each name first; `RECALL_ON_OPEN` only in the listing; the size of `*.vhdx` by name; `Windows.old` and `$WINDOWS.~BT` may have hard links | A review before the merge, and the first run on real Linux |
| 2026-12-25 | §3.5: `resolve.rs` follows links by hand instead of `canonicalize`; known folders of Windows without `dirs` | A start must not mount or ask another computer |
| 2026-12-25 | §3.8: the trash of Linux is asked of the file manager first; programs start in the home | The address needs a module that is often missing; the folder of an AppImage goes away |
| 2026-12-25 | §3.5: a Downloads without a known place is closed by its name; wrong variables of OneDrive are ignored | A second look at the review's changes |
