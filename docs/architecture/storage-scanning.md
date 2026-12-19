# Storage scanning (milestone M5)

Design notes for FR-40…FR-42. The detailed spec will be written in
`docs/specs/` when M5 starts; this page fixes the constraints.

## Categories

| Category | Path(s) | Notes |
| --- | --- | --- |
| Trash | `~/.Trash` | Needs Full Disk Access |
| Downloads | `~/Downloads` | Separate TCC prompt + `NSDownloadsFolderUsageDescription` |
| App caches | `~/Library/Caches` | Generally safe to clear |
| iPhone/iPad backups | `~/Library/Application Support/MobileSync/Backup` | Needs Full Disk Access |
| Docker | `~/Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw` | Sparse file: count allocated size |
| Xcode | `~/Library/Developer/Xcode/{DerivedData,Archives,iOS DeviceSupport}`, `~/Library/Developer/CoreSimulator/Devices` | Often tens of GB |
| `node_modules` | bounded search under `~` (skip `~/Library`), depth limit | Opt-in |
| Package caches | `~/.npm`, `~/.cargo/registry`, `~/.gradle`, Homebrew cache | |
| Mail / Messages attachments | `~/Library/Mail`, `~/Library/Messages/Attachments` | Needs Full Disk Access |
| Local Time Machine snapshots | `tmutil listlocalsnapshots /` | No per-snapshot size; infer from purgeable |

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
- Unreadable locations (EPERM) are **reported**, not hidden: "N places I can't see".

## Full Disk Access

- Optional. Core features (memory, CPU, free space) work without it.
- Detection: try to open a TCC-protected path such as `~/Library/Safari`; there is no
  API.
- Deep link: `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`
  (re-verify on macOS 26/27 when implementing).
- TCC grants are tied to the code signature: builds signed with the project's
  self-signed certificate should keep the grant across updates; ad-hoc builds do
  not ([ADR-0011](decisions/0011-free-distribution-self-signed.md)). In
  `tauri dev`, access is attributed to the terminal — test with signed builds.

## Actions

v1 (M5) only **shows** items (sizes, "Show in Finder", link to System Settings ›
Storage). Destructive cleanups are P2 (FR-34): always move to Trash with
`NSFileManager trashItemAtURL` or use the official tool (`xcrun simctl delete
unavailable`), always confirmed.
