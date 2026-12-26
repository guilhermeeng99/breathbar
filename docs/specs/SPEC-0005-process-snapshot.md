# SPEC-0005: Process snapshot

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending: AC-8; AC-13's release-build run, see §7) |
| Milestone | M1 |
| Requirements | NFR-3 (per-process footprint ± 10%), NFR-1 (cost), NFR-2; inputs to FR-5 (tooltip reason) and FR-14/FR-15 (top apps, M3) |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0004](../architecture/decisions/0004-memory-pressure-and-footprint.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md) |
| Depends on | SPEC-0004 (scheduler, `AppState`, `MemorySample.used`, the §3.3 scheduling contract); consumed by SPEC-0006 (tooltip reason), whose `RenderOutcome.elevate_processes` sets the 5 s cadence |
| Branch / PR | `spec/0005-process-snapshot` (cut from `spec/0004-sampler-and-collectors`) / #15 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

Breathbar needs to say *who* is using the Mac: "Chrome uses 6.1 GB". This spec adds
a Rust module that lists every process, reads the same memory number Activity
Monitor shows (`phys_footprint`), and groups helper processes into the app the
user knows. Processes Breathbar may not read (root and other users) go into one
"macOS (system)" bucket. Terminals and code editors are an exception: a `node` or
`cargo` started from them gets its own row, so the user is never told "Terminal
uses 9 GB".

The snapshot runs on the sampler thread, does no main-thread work, and costs about
23 ms of CPU per refresh on a Mac with ~700 processes (measured, §3.8). It feeds the
M1 tooltip and, in M3, the panel's top apps.

## 2. Scope

**In scope**
- Module `src-tauri/src/processes/`: types, the long-lived `ProcessSampler`, the
  FFI calls and the pure grouping logic.
- Enumeration and per-process CPU time with `sysinfo` 0.40.5 (CPU % computed by
  Breathbar from time deltas); `phys_footprint` with
  `proc_pid_rusage(RUSAGE_INFO_V4)`.
- Grouping: responsible pid (private SPI through `dlsym`), main-bundle and
  outermost-`.app` rules, parent-chain fallback.
- The terminal and IDE exception.
- App names from the bundle's `Info.plist`, read off the main thread, cached.
- The system bucket and the readable / unreadable counts.
- Cost budget, measured; accuracy checks against `top` (agent) and Activity
  Monitor (owner).

**Out of scope**
- **Icons.** Deferred to SPEC-0011 (M3), with no API in M1. See §3.7.
- The IPC DTO and the `get_snapshot` command (SPEC-0011).
- Expanding an app into its processes (FR-15, SPEC-0011). M1 keeps the pids per
  row, so nothing is lost.
- The CPU system bucket and the transient-cause dictionary, including detecting
  root processes "by presence" (SPEC-0007). §3.9 confirms the data is available.
- Quit and force quit (SPEC-0014). §3.5 states what SPEC-0014 must handle for own
  rows.
- Timing: *when* to refresh is decided by the SPEC-0004 scheduler, using the
  cadence in §3.6.

## 3. Design

### 3.1 Data types (shared contract)

```rust
#[derive(Clone, Debug)]
pub struct ProcessSnapshot {
    pub at: Instant,
    pub apps: Vec<AppUsage>,        // every readable app, sorted (§3.4 step 5)
    pub system_bucket_bytes: u64,   // max(0, used − Σ readable footprints); a lower bound (§6)
    pub readable_count: usize,      // processes whose footprint was read
    pub unreadable_count: usize,    // EPERM or another error, not ESRCH
}

#[derive(Clone, Debug)]
pub struct AppUsage {
    pub key: String,                // see "Key" below
    pub name: String,
    pub bundle_id: Option<String>,
    pub bundle_path: Option<PathBuf>,
    pub pids: Vec<i32>,             // ascending
    pub memory_bytes: u64,          // Σ phys_footprint of `pids`
    pub cpu_pct: f32,               // Σ cpu_raw (§3.3 step 5) / logical CPUs, 0..=100
    pub own_row: bool,              // terminal/IDE exception (§3.5); true ⇔ key starts with "own:"
}

impl ProcessSnapshot {
    pub fn top_by_memory(&self, n: usize) -> &[AppUsage];     // apps is already sorted
    pub fn top_by_cpu(&self, n: usize) -> Vec<&AppUsage>;     // same tie-breaks
    pub fn readable_cpu_pct(&self) -> f32;                    // Σ apps.cpu_pct, for SPEC-0007
}
```

**Key** (refines the contract, which said "bundle id or exec path"). Each kind has
its own namespace, so two kinds never merge into one row:
1. `<bundle id>`: compared ASCII case-insensitively and stored lower-case. Bundle
   ids hold only letters, digits, `-` and `.`, so they can never contain `:` and
   cannot collide with the prefixed kinds below;
2. `bundle:<bundle path>`, when the bundle has no `CFBundleIdentifier`;
3. `exe:<executable path>`, for standalone processes outside any app bundle;
4. `name:<process name>`, when the path cannot be read. This is rare: on the test
   Mac `proc_pidpath` succeeded for all 713 pids. It happens when a process exits
   mid-refresh;
5. `own:` followed by an `exe:` or `name:` key, for own rows (§3.5). Own rows
   exist **only** for executables outside any `.app` bundle; a terminal- or
   IDE-attributed process inside another app's bundle goes into that app's normal
   row (key 1 or 2, `own_row = false`, §3.4 step 3). So a `node` started from
   Terminal (`own:exe:/opt/homebrew/bin/node`) and a `node` run by a launchd agent
   (`exe:/opt/homebrew/bin/node`) are two rows, and `own_row` is never ambiguous.
   That matters for SPEC-0014, which quits own rows per pid.

Two copies of one bundle id at different paths (two Chrome versions) share a row.
Activity Monitor would show them apart. That is accepted for M1 and noted for
SPEC-0011.

Nothing in these types is serialised in M1. `Instant` stays internal; SPEC-0011
defines the DTO.

**Derives and cloning.** Both types derive `Clone` and `Debug`, because SPEC-0004's
`AppState` (`#[derive(Clone, Debug, Default)]`) holds
`processes: Option<ProcessSnapshot>` and the worker clones the state once per
publishing wake, then renders the unlocked clone. A clone of ~300 rows (a `String`,
an optional `PathBuf`, a short `Vec<i32>` each) is a few tens of microseconds at
most every 2–5 s, so the field stays a plain `Option<ProcessSnapshot>`, matching
SPEC-0004 and SPEC-0006 (`state.processes.as_ref()`). `Arc<ProcessSnapshot>` is the
fallback if a profile ever shows the clone (§6).

### 3.2 Module layout

```text
src-tauri/src/processes/
├── mod.rs       # types (§3.1), ProcessSampler, refresh flow
├── group.rs     # PURE: RawProc → Vec<AppUsage>, system bucket, sort
├── paths.rs     # PURE: main_bundle, outermost_app, is_inside, file names
├── hosts.rs     # PURE: terminal/IDE bundle id list and matcher
├── bundle.rs    # NSBundle Info.plist lookup + cache (off main thread)
├── ffi.rs       # proc_pid_rusage, proc_pidpath, responsibility SPI, CPU count
└── tests.rs     # table-driven tests for group.rs (cfg(test))
```

The pure files know nothing about libc or objc2. `group.rs` takes the bundle lookup
as a trait, so tests inject a map:

```rust
pub struct RawProc {
    pub pid: i32,
    pub ppid: Option<i32>,
    pub path: Option<PathBuf>,        // proc_pidpath, cached per (pid, start_time)
    pub responsible: Responsible,     // §3.3
    pub footprint: Footprint,         // Read(u64) | Unreadable | Gone
    pub cpu_raw: f32,                 // §3.3 step 5: 100 = one core, 0 if no CPU time used
    pub name: String,                 // sysinfo name(), only for the `name:` key
}
pub enum Responsible { Pid(i32), Unknown /* call failed */, Unsupported /* symbol missing */ }

pub trait BundleLookup { fn meta(&mut self, bundle: &Path) -> BundleMeta; }
pub struct BundleMeta { pub id: Option<String>, pub name: String }

pub fn group(procs: &[RawProc], used_bytes: u64, logical_cpus: u32,
             bundles: &mut dyn BundleLookup) -> (Vec<AppUsage>, GroupTotals);
```

### 3.3 Collecting (`mod.rs`, `ffi.rs`)

`ProcessSampler` lives on the sampler thread for the app's lifetime:

```rust
pub struct ProcessSampler {
    system: sysinfo::System,                     // ONE long-lived instance
    pid_meta: HashMap<i32, PidMeta>,             // path, responsible pid, last CPU ms, per (pid, start_time)
    bundles: BundleCache,                        // §3.6
    logical_cpus: u32,
    last_refresh: Option<Instant>,               // set by the priming refresh in new()
}
impl ProcessSampler {
    pub fn new() -> Result<Self, ProcessError>;              // primes CPU (below)
    pub fn primed_at(&self) -> Instant;                      // for the scheduler (below)
    pub fn refresh(&mut self, used_bytes: u64) -> Option<ProcessSnapshot>;
}
```

The worker creates the `ProcessSampler` on the sampler thread when that thread
starts. `sampler::spawn` is the last step of `setup()` (I18n, `SharedAppState` and
`TrayState` are managed, the panel and tray exist), so everything the first
publish touches already exists.

**Dependency.** `sysinfo = { version = "0.40.5", default-features = false,
features = ["system"] }`. The default features pull in disk, network, GPU and
component code that Breathbar does not use. Without `multithread` sysinfo does not
pull in rayon, so a refresh runs on the calling thread, with no thread pool. New in
`Cargo.lock`: `sysinfo`, `objc2-io-kit` 0.3.2 (same objc2 family as tauri's). Both
were checked with `cargo tree`.

**Refresh steps**, all on the sampler thread:

1. **Guard.** If the last refresh (the priming one included) was less than 200 ms
   ago (`sysinfo::MINIMUM_CPU_UPDATE_INTERVAL`), return `None` and keep the
   previous snapshot. Over such a short interval the CPU deltas of step 5 are
   mostly rounding (1 ms granularity). The scheduler never asks this often (the
   first `Processes` job is ≥ 250 ms after priming, then 2 s minimum, below); the
   guard is a pure `should_refresh(last, now)` with a unit test. A refused refresh
   would cost a whole closed period (30 s) without an app name in the tooltip, which
   is why the scheduling contract below exists.
2. **Enumerate.** `system.refresh_processes_specifics(ProcessesToUpdate::All, true,
   ProcessRefreshKind::nothing().with_cpu())`. `.with_cpu()` is still needed: it is
   what makes sysinfo refresh `accumulated_cpu_time()` (step 5).
   - Not `.with_memory()`: sysinfo's memory is RSS (`pti_resident_size`), which does
     not match Activity Monitor (ADR-0004).
   - Not `.with_exe(…)`: sysinfo's exe comes from `KERN_PROCARGS2`, which holds
     `argv[0]`'s exec path. That path can be relative or a symlink. Breathbar uses
     `proc_pidpath` instead (step 4).
3. **Footprint.** For each pid: `proc_pid_rusage(pid, RUSAGE_INFO_V4, …)` →
   `ri_phys_footprint`.
   - `0` → `Footprint::Read(bytes)`.
   - `-1` with `EPERM` → `Unreadable`. These are root and other users' processes.
     Measured: 293 of 713.
   - `ESRCH` → `Gone`. The process exited between steps 2 and 3. It is counted in
     neither total.
   - Any other errno → `Unreadable`. It is logged once per errno value at `Debug`.

   libc declares the buffer as `*mut rusage_info_t`, and `rusage_info_t` is itself
   `*mut c_void`. So the call passes `ri.as_mut_ptr().cast()` on a
   `MaybeUninit::<rusage_info_v4>::zeroed()`, as in metrics-collection.md.
4. **Per-pid metadata**, created once per `(pid, start_time)` (sysinfo
   `start_time()`), then cached:
   - `path`: `proc_pidpath` into a `PROC_PIDPATHINFO_MAXSIZE` (4096) buffer.
     It is **re-read on every refresh** for a pid whose footprint is `Read`:
     `exec` replaces the image but keeps both the pid and the start time
     (xpcproxy before it execs the service, `#!/usr/bin/env` and pyenv/nvm shims,
     `exec "$@"` launchers, the fork-to-exec gap). A path cached from before the
     exec would keep the process under the wrong key for its whole life.
     sysinfo's `name()` cannot detect the exec: it is only filled while empty.
   - `responsible`: the SPI (below). Cached: exec does not change it.

   The cache is pruned to the live pids after each refresh. A reused pid has a new
   start time, so it gets fresh metadata.
5. **CPU, computed by Breathbar.** sysinfo's `cpu_usage()` is **not** used. In
   0.40.5 on macOS it is only updated when the process's CPU time grew
   (`compute_cpu_usage`, `src/unix/apple/macos/process.rs`: `if total_time_diff > 0
   { p.cpu_usage = … }`). A stopped, idle or suspended process therefore keeps its
   last non-zero value for ever. The review experiment showed it: `yes` at 100%,
   then `SIGSTOP`, and three refreshes 2 s apart still read 0.2–0.3 while
   `accumulated_cpu_time` stayed frozen. Instead:
   - `PidMeta` keeps `(cpu_ms, at)` from the previous refresh, per
     `(pid, start_time)`;
   - `cpu_raw = (accumulated_cpu_time() − prev.cpu_ms) / (now − prev.at in ms) × 100`
     (saturating; 100 = one full core). A zero delta gives exactly 0;
   - a pid seen for the first time (or reused, with a new start time) has no
     previous value and reads 0;
   - `accumulated_cpu_time()` is `pti_total_user + pti_total_system` in ms
     (sysinfo converts with the timebase), so at the 2 s cadence the resolution is
     0.05% of a core;
   - the time base is `Instant`, which on macOS does not advance during sleep, and
     process CPU times stop too, so the first delta after wake is valid;
   - unreadable processes read 0 (sysinfo cannot read their task info either).

   The arithmetic is a pure `cpu_raw(prev, now_ms, now)` in `mod.rs` with unit
   tests (AC-4).
6. **Group** (§3.4) and build the snapshot. `used_bytes` is `MemorySample.used`
   (app + wired + compressed), as the worker passes it (scheduling contract below).
7. Log exactly one `Debug` line per refresh:
   `processes: refreshed apps=<n> readable=<n> unreadable=<n> took=<ms>ms`, where
   `apps` is `apps.len()`, `readable` and `unreadable` are the snapshot's counts and
   `took` is the refresh's wall time in whole milliseconds (steps 2–6). It holds no
   process names; names are never logged above `Debug` anyway, following the
   SPEC-0001 logging rule.

**First CPU reading and the scheduling contract with SPEC-0004.** A process seen for
the first time has no previous CPU time, so its first reading is 0. `new()`
therefore runs one priming refresh (steps 2–5, no snapshot) and records
`primed_at()`. The contract, which SPEC-0004 implements in its scheduler and worker:

- **First `Processes` job no earlier than `primed_at() + 250 ms`.** At `Start` the
  worker runs `Fast` first, then the disk jobs, then `Processes` once that bound has
  passed. The first snapshot therefore exists within about a second of launch, not
  one closed period (30 s) later.
- **Inside one `execute(plan)`, `Fast` runs before `Processes`.**
- **`used_bytes`** is the `MemorySample.used` from that tick's `Fast` if it ran,
  otherwise from the latest `Sample`. If no `MemorySample` exists yet, the worker
  skips the process refresh for that tick and logs at `Debug`.
- SPEC-0004 has the matching scheduler/worker tests.

A process that starts between two refreshes shows 0% CPU in its first snapshot.
That is accepted and documented.

**Responsibility SPI** (`ffi.rs`):

```rust
type RespFn = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
static RESP: OnceLock<Option<RespFn>> = OnceLock::new();
// dlsym(RTLD_DEFAULT, c"responsibility_get_pid_responsible_for_pid"); null → None
pub fn responsible_pid(pid: i32) -> Responsible;  // > 0 → Pid, ≤ 0 → Unknown, no symbol → Unsupported
```

- The symbol is resolved once. If it resolves, `debug!` logs
  `responsibility SPI: available` once. If it is missing, `info!` logs it once, and
  grouping falls back to paths (§3.4). That is the documented graceful degradation for
  private API in AGENTS.md.
- Verified on macOS 27.0.1: the symbol resolves, and it returned a pid > 0 for all
  420 readable processes. It fails for other users' pids, as research said.
- The `transmute` from `*mut c_void` to `RespFn` gets a `SAFETY:` comment.

**Logical CPUs.** Read once in `new()` with `std::thread::available_parallelism()`.
On macOS that is `_SC_NPROCESSORS_ONLN`, which equals `hw.logicalcpu` (10 on the
test Mac). If it fails, `new()` returns `Err`.

**Errors.** `ProcessError` covers `System::new()` failing and the CPU count missing.
On `Err` the scheduler logs at `error!` and keeps `AppState.processes = None`. The
tray then works without the app name in the tooltip reason (SPEC-0006). This is a
documented degradation, not a silent one.

### 3.4 Grouping (`group.rs`, `paths.rs`)

Only readable processes become rows. For each readable process `p`:

1. **Find the host bundle.**
   - If `p.responsible` is `Pid(r)`: host = `r` (may equal `p`). Take `r`'s path from
     the pid cache, or look it up once if `r` is not in the list. Then
     `host_bundle = main_bundle(path(r))`. If that is `None` and `r ≠ p`, try
     `outermost_app(p.path)`.
   - If it is `Unknown` or `Unsupported`:
     - `host_bundle = outermost_app(p.path)`;
     - if that is `None`, walk `ppid` upward and take the first ancestor with an
       `outermost_app`. The walk stops at pid ≤ 1, after 32 hops, or on a repeated
       pid.

     The ppid walk is used **only** in this fallback. With the SPI available, a
     process that disclaimed responsibility (for example, a CLI agent launched by
     an app's helper) stays its own row, as the system intends.
2. **Path rules** (pure, `paths.rs`):
   - `main_bundle(exe)` (the **main-bundle rule**): if `exe` is
     `<B>.app/Contents/MacOS/<file>`, start from `<B>.app`, the innermost bundle
     whose main executable this is. Then, while that bundle sits inside another
     `.app` **and its parent directory is not named `Applications`**, it is a helper
     (in `Contents/Frameworks`, `Contents/Helpers`, `Contents/Library`, …), so move
     out to the next enclosing `.app`. If `exe` is not a bundle's main executable,
     the result is `outermost_app(exe)`.
     - Example: Simulator at
       `/Applications/Xcode.app/Contents/Developer/Applications/Simulator.app/Contents/MacOS/Simulator`
       → `Simulator.app` (its parent directory is `Applications`), not `Xcode.app`.
     - Example: `…/node_modules/electron/dist/Electron.app/Contents/Frameworks/Electron Helper (Renderer).app/Contents/MacOS/Electron Helper (Renderer)`
       → `…/dist/Electron.app`.
     - Example: `/Applications/Xcode.app/Contents/Developer/usr/bin/git` is not a
       main executable → `outermost_app` → `Xcode.app`.
   - `outermost_app(exe)`: the first path component ending in `.app`.
     - Example:
       `/Applications/Google Chrome.app/…/Google Chrome Helper (Renderer).app/Contents/MacOS/…`
       → `/Applications/Google Chrome.app`.
   - `is_inside(bundle, exe)`: component-wise prefix. `/A/Foo.app` does not contain
     `/A/Foo.app2/x`.
3. **Terminal/IDE exception** (§3.5). It applies when the host bundle's id is a dev
   host and `!is_inside(host_bundle, p.path)`. Then:
   - **Executable inside some other `.app`**
     (`app = main_bundle(p.path)` is `Some`): the process goes into that app's
     **normal row**. Key = the app's key (§3.1: id or `bundle:` path, no `own:`),
     name = `BundleMeta.name`, `bundle_id` and `bundle_path` set,
     `own_row = false`. If the app is also running normally, both land in the same
     row (one key). So `electron .` from Terminal is one "Electron" row with all
     its helpers, and `git` from Xcode's toolchain run in Terminal counts in the
     Xcode row (`com.apple.dt.xcode`), merged with Xcode itself if it is open.
   - **Executable inside no `.app`** (Homebrew, `~/.cargo/bin`, `target/debug`,
     `.xpc` services in system frameworks): an **own row** keyed
     `own:exe:<executable path>` (or `own:name:<process name>` with no path), name =
     the executable's file name, `bundle_id` and `bundle_path` `None`,
     `own_row = true`.
   - **XPC services attributed to a dev host** (WebKit's `WebContent`, `GPU`,
     `Networking`, and other `.xpc` executables). The exact rule: such a process
     joins the row of its responsible process's own-row key when that responsible
     process is itself an own row; otherwise it is an own row named by its
     executable (`own:exe:<path>`). Responsibility passes from a client to the XPC
     services it uses, so under a terminal the responsible pid of the XPC process is
     the terminal itself, not the app that asked, and the SPI does not reveal the
     client. In practice the second branch always applies: the `WebContent`
     processes of every terminal-launched app share one
     `com.apple.WebKit.WebContent` row (accepted, §6).
4. **Otherwise**:
   - With a host bundle: key = id or `bundle:` path (§3.1), name =
     `BundleMeta.name`, `bundle_id` and `bundle_path` set.
   - Without one (launchd agents, XPC services, CLI tools): a standalone row. Key =
     `exe:<executable path>`, name = file name (`mdworker_shared`, `cloudd`).
5. **Aggregate** by key:
   - `memory_bytes += footprint`;
   - `cpu_raw` summed, then `cpu_pct = (Σ cpu_raw / logical_cpus).clamp(0, 100)`;
   - `pids` sorted.

   **Sort** by `memory_bytes` desc, then `cpu_pct` desc, then `key` asc. A total
   order keeps the tray dedupe in SPEC-0006 stable.
6. **Totals.**
   - `system_bucket_bytes = used_bytes.saturating_sub(Σ readable footprints)`;
   - `readable_count` and `unreadable_count` as in §3.3 step 3.
   - Σ is over all readable processes. That equals Σ `apps.memory_bytes`, and a
     unit test checks it.

Breathbar is grouped like any other app (UX spec §3.3: "honesty over vanity"). Its
WKWebView processes have Breathbar as their responsible pid, so they count under
Breathbar. That was observed on this Mac with Pacebar: `com.apple.WebKit.WebContent`
→ Pacebar. Under `tauri dev` the binary (`target/debug/breathbar`) is not in a
bundle, so it shows as an own row "breathbar" of the terminal that started it, and
its WebKit processes land in the shared `com.apple.WebKit.*` own rows (step 3).

### 3.5 Terminal and IDE exception (`hosts.rs`)

Children of a terminal or editor are the user's own work, not the host app's. Every
id below was checked: in the app's `Info.plist` on this Mac, or in the Homebrew cask
zap paths (`formulae.brew.sh/api/cask.json`, read 2026-12-20).

| Host | Bundle id(s) | Evidence |
| --- | --- | --- |
| Terminal | `com.apple.Terminal` | local `Info.plist` |
| iTerm2 | `com.googlecode.iterm2` | cask `iterm2` |
| Warp | `dev.warp.Warp-Stable`, `dev.warp.Warp-Preview` | casks `warp`, `warp@preview` |
| Ghostty | `com.mitchellh.ghostty` | cask `ghostty` |
| kitty, Alacritty, WezTerm, Hyper, Tabby | `net.kovidgoyal.kitty`, `org.alacritty`, `com.github.wez.wezterm`, `co.zeit.hyper`, `org.tabby` | casks (added: same class of app) |
| VS Code | `com.microsoft.VSCode`, `com.microsoft.VSCodeInsiders` | local `Info.plist`; cask `visual-studio-code@insiders` |
| Cursor | `com.todesktop.230313mzl4w4u92` | cask `grok-build-app` (names "Grok Build", "Cursor") |
| Antigravity (VS Code fork) | `com.google.antigravity` | local `Info.plist` (added) |
| Zed | `dev.zed.Zed`, `dev.zed.Zed-Preview` | casks `zed`, `zed@preview` |
| JetBrains IDEs | prefix `com.jetbrains.` (e.g. `.intellij`, `.intellij.ce`, `.pycharm`, `.WebStorm`, `.goland`, `.rustrover`, `.CLion`, `.PhpStorm`, `.rider`, `.rubymine`, `.datagrip`) | casks |
| Android Studio (JetBrains-based) | `com.google.android.studio` | local `Info.plist` (added) |
| Claude Code CLI host | `com.anthropic.claude-code` | local `Info.plist` (`…/claude-code-fixed/a/claude.app`: `CFBundleName` "Claude Code", `LSBackgroundOnly` true) (added after review) |

- **Matching.** Exact ids, plus the one prefix, compared ASCII case-insensitively.
  The list is a `const` slice with a unit test per entry.
- **Why the Claude Code CLI host is on the list.** On this Mac the `claude` CLI is
  the main executable of a bundle (`claude.app/Contents/MacOS/claude`,
  `com.anthropic.claude-code`), and the shells it runs name it as their responsible
  process (observed: `/bin/zsh` → pid 4511, that executable). Without the entry,
  every `bash`, `cargo` and `rustc` an agent runs would group into one row:
  "Claude Code uses 9 GB" during a build, the failure this exception exists to
  prevent.
- **Deliberately not on the list:**
  - Xcode (`com.apple.dt.Xcode`): its compilers and build tools are Xcode's work,
    and "Xcode uses 5 GB" is what the user expects.
  - Claude desktop (`com.anthropic.claudefordesktop`): it is a chat app, not a
    terminal. Its agent sessions run through the CLI host above, which is listed
    separately.

  Both are revisited in §6.
- **The host's own helpers stay with the host.** VS Code's `Code Helper (Plugin)`
  is inside `Visual Studio Code.app`, so it groups under VS Code. `node` from
  `/opt/homebrew/bin` and `rust-analyzer` from `~/.vscode/extensions` are outside it
  and outside any `.app`, so they are own rows.
- **Apps started from a host are grouped as apps.** An executable inside some other
  `.app` goes into that app's normal row by the main-bundle rule (§3.4 step 3),
  with `own_row = false` and the app's own key, so an Electron app run with `electron .` is one "Electron" row,
  not one row per helper. Tools that only live inside a bundle follow the same
  rule: Xcode's `usr/bin/git` from Terminal counts under Xcode; Command Line Tools'
  `/Library/Developer/CommandLineTools/usr/bin/git` is in no `.app`, so it is an
  own row "git".
- **Own rows (executables in no `.app`) are keyed by `own:` + executable path,** so eight `rustc` processes
  from one `cargo build` form one row, "rustc", with eight pids.
  - FR-15 (M3) can expand them.
  - **SPEC-0014 must handle an own row with several pids:** list them in the
    confirmation, and use `kill(SIGTERM)` per pid, never the host app.
    metrics-collection.md says "that pid"; it is updated to "those pids".

### 3.6 Names (`bundle.rs`) — no main-thread work

Names come from the bundle's `Info.plist` on the **sampler thread**:
1. `NSBundle::bundleWithPath(path)`;
2. `objectForInfoDictionaryKey("CFBundleDisplayName")`;
3. else `objectForInfoDictionaryKey("CFBundleName")`;
4. else the bundle's file stem.

The id comes from `bundleIdentifier()`.

- **Why not `NSRunningApplication.localizedName`:**
  - It only covers apps that are running *as apps*.
  - Its time-varying state is refreshed on the main run loop.
  - The task asked to avoid main-thread work on every tick.
- **Measured** (§3.8): across the 65 running apps with a bundle,
  `Info.plist` names matched `localizedName` for every real app. The 8 differences
  were XPC services (`com.apple.WebKit.GPU` → "Pacebar Graphics and Media",
  `QuickLookUIService (Finder)`, …), and those are attributed to their responsible
  app, so they never become rows.
- **Thread safety.** `NSBundle` is `Send + Sync` in objc2-foundation 0.3.2
  (`unsafe impl Send/Sync for NSBundle`), and the lookup ran on a background thread
  in the experiment.
- **Autorelease pool.** Every lookup runs inside `objc2::rc::autoreleasepool`. A
  `std::thread` has no pool, so autoreleased objects would otherwise leak for the
  thread's lifetime.
- **Localisation.** `objectForInfoDictionaryKey` returns the localised value for
  the user's system languages, so a pt-BR Mac gets "Calculadora". Breathbar's own
  language override (FR-61) does not rename other apps. Activity Monitor and Finder
  behave the same way.
- **Cache.** `HashMap<PathBuf, BundleMeta>` keyed by bundle path, so each bundle is
  read once.
  - A first read costs 1–8 ms. At start-up, ~60 bundles cost well under 300 ms,
    once, at utility QoS.
  - **`NSBundle` has its own process-wide cache.** `+[NSBundle bundleWithPath:]`
    returns the same instance per path for the life of the process, with its Info
    dictionary already loaded. Verified in a scratchpad experiment (`nsb/t.m`, fake
    `Foo.app`): the instance outlives the autorelease pool, and after rewriting its
    `Info.plist` from "A" to "B", `bundleWithPath` still returns "A" while
    `NSDictionary dictionaryWithContentsOfURL` returns "B".
  - So Breathbar's map is **never cleared**: clearing it would neither free
    `NSBundle`'s memory nor refresh a name. Both caches are bounded by the number of
    distinct bundles seen since launch (tens to a few hundred, a few KB each), and
    AC-13 measures them together.
  - **Names refresh only on restart.** An app updated in place keeps its old name
    until Breathbar restarts. Accepted: names rarely change across updates.
  - Reading `Info.plist` directly (uncached) was rejected: it loses the localised
    names from `InfoPlist.strings` ("Calculadora" on a pt-BR Mac).
- **Features:** `objc2-foundation` gains `NSBundle`.

### 3.7 Icons: deferred to SPEC-0011

M1 ships **no icon code and no icon cache API.**

- **No consumer.** In M1 only the tooltip uses this module, and it is text. The
  first consumer is the panel's top-apps list (FR-14, M3).
- **Icons need the main thread.** `NSWorkspace::iconForFile` and the
  `NSImage → NSBitmapImageRep → PNG` conversion are AppKit. SPEC-0011 must design
  *when* they run: lazily, on panel open, for the ≤ 5 visible rows plus their
  expansions, through `run_on_main_thread`. That design belongs with the UI that
  drives it.
- **No guessing an API.** A cache API written now, without its caller, would be
  speculative and untested against the real flow.
- **Nothing is lost.** Every row already carries `bundle_path` and `bundle_id`,
  which SPEC-0011 needs as the icon source and cache key.

### 3.8 Cadence and cost budget

**Cadence** (from the overview's
[sampling schedule](../architecture/overview.md#sampling-schedule); the SPEC-0004
scheduler owns the timer):

| State | Process refresh |
| --- | --- |
| Start | once, ≥ 250 ms after the priming refresh, after that tick's `Fast` (§3.3) |
| Panel closed, `elevate_processes` false | every 30 s |
| Panel closed, `elevate_processes` true | every 5 s |
| Panel open | every 2 s, plus one right after `panel:shown` |
| Sleep | none; the first refresh after `didWake` is a normal one |

- **`elevate_processes`** comes from the `RenderOutcome` that SPEC-0006's
  `tray::render` returns; SPEC-0004's `Publisher::publish` returns it and feeds
  `set_elevated`. It is true only when the provisional level (the engine from M2)
  is not OK because of memory, CPU or thermal reasons, never for storage alone. A
  Mac whose only problem is a nearly full disk keeps the 30 s cadence, because the
  app names would not change the storage message and NFR-1 stays cheap.
  `BREATHBAR_FORCE_LEVEL` (SPEC-0006, all builds) feeds the same outcome, so a forced
  `strained` or `critical` behaves like a memory-caused level and also elevates.
- The process refresh runs **in the same tick** as the system sample, after `Fast`.
  It never gets its own timer, so it adds no wake-ups.
- Sleep needs no special handling: `Instant` and process CPU times both stop while
  the Mac sleeps, so the first delta after wake is valid.

**Measured** on the test Mac (macOS 27.0.1, Apple Silicon, 10 logical CPUs, 713
processes, release build, experiment in the scratchpad):

| Step | Wall / CPU per refresh |
| --- | --- |
| `System::new()` | 0.05 ms |
| First `refresh_processes_specifics` (cold) | 8–12 ms |
| Steady-state `refresh_processes_specifics(nothing().with_cpu())` | 19.5–21.9 ms |
| `proc_pid_rusage` × 713 | 1.6–2.1 ms |
| `proc_pidpath` + responsible pid × 713 (cold; after that only `proc_pidpath` for readable pids, about half) | 3.1–4.9 ms |
| `NSBundle` name lookup (cold, per bundle; cached after) | 1–8 ms |

- **Where the time goes.** sysinfo dominates. Its `update_process` calls
  `get_process_infos` on every refresh, which copies `KERN_PROCARGS2` for every
  process, whatever the `ProcessRefreshKind`. This was read in
  `src/unix/apple/macos/process.rs`.
- **DIY comparison.** `proc_listallpids` + `proc_pid_rusage` +
  `proc_pidinfo(PROC_PIDTBSDINFO)` over 716 pids took 3.8–5.7 ms (§6).
- **Steady state** is therefore ≈ 23 ms CPU per refresh.

| Cadence | Average CPU of one core |
| --- | --- |
| 30 s (panel closed, not elevated) | ≈ 0.08% |
| 5 s (panel closed, elevated) | ≈ 0.46% |
| 2 s (panel open; outside NFR-1) | ≈ 1.2% |

**Budget** (AC-11): steady-state median ≤ **35 ms CPU** per refresh with ≥ 600
processes, release build. Cold start ≤ **300 ms** once.

The CPU arithmetic of §3.3 step 5 is a subtraction and a division per pid, so it
does not change these numbers.

**Memory.** sysinfo keeps one `Process` per pid. Without cmd, environ or exe that
is a few hundred bytes each. Add the pid and bundle caches (and `NSBundle`'s own,
§3.6), and the total is well under 1 MB for 700 processes. It counts towards NFR-1's
150 MB.

### 3.9 Facts confirmed for other specs

- **Presence of root processes** (health-model "confirm in SPEC-0005"):
  - `proc_pidpath` succeeded for all 713 pids, including root ones;
  - `mds_stores` runs as `_mds_stores`;
  - sysinfo's `name()` for unreadable pids comes from that path
    (`get_exe_and_name_backup`).

  So SPEC-0007 can detect `mds_stores`, `backupd` and similar by name. It adds that
  field to `ProcessSnapshot` itself; M1 does not need it.
- **`top` is setuid root** (`-r-sr-xr-x root`). It shows memory for every process,
  including other users'. Breathbar cannot do the same without privileges, and does
  not shell out to it (cost, NFR-1). The agent uses it only to *verify* (AC-7).
- **`proc_pidinfo(PROC_PIDTBSDINFO)` also fails for root processes** (420 of 716
  succeeded). sysinfo therefore has no `parent()` or `user_id()` for them. Grouping
  only needs these for readable processes.
- **The system bucket is a lower bound** (§6). SPEC-0007's presence-only causes
  ("only when the macOS (sistema) bucket is among the top consumers") must allow
  for it reading low, or 0, exactly under compression.

### 3.10 Files

| File | Approx. lines | Content |
| --- | --- | --- |
| `src-tauri/src/processes/mod.rs` | < 250 | types (§3.1), `ProcessSampler`, refresh flow, `should_refresh`, `cpu_raw`, smoke tests |
| `src-tauri/src/processes/group.rs` | < 250 | pure grouping, totals, sort, `top_by_*` |
| `src-tauri/src/processes/paths.rs` | < 150 | pure path rules + their tests |
| `src-tauri/src/processes/hosts.rs` | < 100 | dev-host list, matcher + tests |
| `src-tauri/src/processes/bundle.rs` | < 130 | `NSBundle` lookup in an autorelease pool, `BundleCache` |
| `src-tauri/src/processes/ffi.rs` | < 200 | `footprint`, `pid_path`, `responsible_pid`, `logical_cpus`; ignored bench/dump tests |
| `src-tauri/src/processes/tests.rs` | < 380 | table-driven tests for `group.rs` with a fake `BundleLookup` |
| `src-tauri/Cargo.toml` | +3 | `sysinfo` (no default features, `system`), `libc` (already in the lock at 0.2.192; now direct), `objc2-foundation` feature `NSBundle` |
| `src-tauri/src/lib.rs` | +1 | `mod processes;` (the SPEC-0004 scheduler owns the `ProcessSampler`) |

**Docs updated in the same PR**:
- `docs/architecture/overview.md`: the layout gets `processes/` instead of
  `sampler/processes.rs`, and `apps.rs` is split by milestone. The sysinfo line
  drops `.with_memory()`.
- `docs/architecture/metrics-collection.md`:
  - names from `Info.plist` off the main thread, refreshed only on restart; icons
    in SPEC-0011; own rows hold "those pids"; the dev-host list (with
    `com.anthropic.claude-code`);
  - the exception condition changes from "terminal or IDE … **or** outside that
    app's bundle" to "responsible app is a terminal/IDE **and** the executable is
    outside its bundle", plus the §3.4 step 3 sub-rules (inside another `.app` →
    that app; in no `.app` → own row; XPC services);
  - the per-process CPU line drops `.with_memory()` and says CPU comes from
    `accumulated_cpu_time()` deltas, not `cpu_usage()` (§3.3 step 5);
  - keys are namespaced (`own:`, `exe:`, `bundle:`, `name:`).
- `docs/architecture/overview.md` sampling schedule: the 5 s process cadence
  follows `elevate_processes` (memory, CPU or thermal), not any "verdict ≠ OK".
- `docs/product/health-model.md`: presence detection confirmed (§3.9).
- `docs/roadmap.md`: M1's SPEC-0005 line drops "icon cache" (it reads "app
  grouping, names"); the icon cache moves to SPEC-0011 (M3) in that milestone's
  list (§3.7).
- `docs/owner-checklist.md`: AC-8.
- The roadmap checkbox, the devlog entry and `docs/specs/README.md`.

## 4. Acceptance criteria

Agent checks run on this Mac (macOS 27, Apple Silicon) with a release build unless
noted. "Owner check" items go to the [owner checklist](../owner-checklist.md).

- [x] AC-1: Unit tests (`paths.rs`):
      - `main_bundle` for an app's main executable, for Simulator inside Xcode
        (→ `Simulator.app`), for a helper app's main executable in
        `Contents/Frameworks/…/X Helper.app/Contents/MacOS/X Helper` (→ the
        enclosing app), for Electron's helper under `node_modules/electron/dist`
        (→ `Electron.app`), and for a non-main executable
        (`Xcode.app/Contents/Developer/usr/bin/git` → `Xcode.app`);
      - `outermost_app` with zero, one and nested `.app` components;
      - `is_inside` with a look-alike prefix (`Foo.app` vs `Foo.app2`).
- [x] AC-2: Unit tests (`hosts.rs`): every listed id matches, also in other letter
      case, including `com.anthropic.claude-code`; `com.jetbrains.goland` matches
      by prefix; `com.apple.dt.Xcode`, `com.anthropic.claudefordesktop` and
      `com.jetbrainsx.foo` do not.
- [x] AC-3: Table-driven tests (`tests.rs`) with a fake `BundleLookup`, one case
      each:
      - Chrome helpers grouped through the responsible pid;
      - the same helpers with `Responsible::Unsupported` (outermost `.app`);
      - a bundle-less process with `Unknown`, grouped through the ppid walk; the
        walk stops on a cycle and after 32 hops;
      - a disclaimed CLI with `Pid(self)` and no bundle stays standalone (no ppid
        walk);
      - `node` (exe `/opt/homebrew/bin/node`) and a VS Code helper inside the bundle,
        both with VS Code responsible → `node` is an own row
        (`own:exe:/opt/homebrew/bin/node`) and the helper is in the VS Code row;
      - `git` at `/Applications/Xcode.app/Contents/Developer/usr/bin/git` with
        Terminal responsible → in the Xcode row, key `com.apple.dt.xcode`,
        `own_row = false`; with Xcode itself also running (its own pid,
        responsible = itself) → **one** Xcode row holding both pids; `git` at
        `/Library/Developer/CommandLineTools/usr/bin/git` → own row "git"
        (`own:exe:…`, `own_row = true`);
      - `…/node_modules/electron/dist/Electron.app/Contents/MacOS/Electron` plus
        its `Contents/Frameworks/Electron Helper (Renderer).app/…` and
        `Electron Helper (GPU).app/…`, all with Terminal responsible → one
        "Electron" row with all three pids, key = Electron's bundle id,
        `own_row = false`;
      - no row whose key starts with `own:` has a `bundle_path` (own rows are only
        for executables outside any `.app`);
      - a `com.apple.WebKit.WebContent` XPC executable with Terminal responsible →
        own row named `com.apple.WebKit.WebContent`, key `own:exe:<path>`;
      - responsible = `…/claude.app/Contents/MacOS/claude` (id
        `com.anthropic.claude-code`), child `/opt/homebrew/bin/cargo` → own row
        "cargo", not "Claude Code";
      - the same executable (`/opt/homebrew/bin/node`) once with Terminal
        responsible and once with `Pid(self)` and no bundle → two rows,
        `own:exe:…` (`own_row = true`) and `exe:…` (`own_row = false`);
      - three `rustc` processes → one own row with three pids;
      - a bundle without an id → keyed `bundle:<path>`;
      - a process without a path → `name:` key;
      - unreadable and gone processes → counted correctly and in no row;
      - the system bucket saturates at 0 when Σ > used;
      - Σ `apps.memory_bytes` equals Σ readable footprints;
      - CPU: 250 raw over 10 CPUs → 25.0, and a value above 100 is clamped;
      - the sort is total (equal memory → CPU → key);
      - `top_by_memory(5)` and `top_by_cpu(5)` with fewer than 5 apps.
- [x] AC-4: Unit tests (`mod.rs`):
      - `should_refresh` is false 199 ms after the last refresh and true at 200 ms
        and with no previous refresh;
      - `cpu_raw`: 1000 ms of CPU over 2000 ms → 50.0; an unchanged CPU time → 0.0
        (the stale-value case); no previous value → 0.0; a CPU time lower than the
        previous one (never expected) → 0.0, no panic.
- [x] AC-5: Smoke tests (not ignored; run in CI on macOS):
      - `footprint(own pid)` is `Read(n)` with `n > 0`;
      - `footprint(1)` is `Unreadable` (launchd is root);
      - a pid that does not exist is `Gone`;
      - `ProcessSampler::new()` then a `refresh` ≥ 200 ms later returns a snapshot
        with `readable_count > 0`, `unreadable_count > 0`, a row whose `pids`
        contain the test's own pid, and `system_bucket_bytes ≤ used_bytes`.

      No exact values are asserted, so the tests are not flaky on CI runners.
- [x] AC-6: The responsibility symbol resolves on macOS 27: a smoke test that
      `responsible_pid(own pid)` is not `Unsupported`, plus the `Debug` line
      `responsibility SPI: available` at start in a **debug build** (`bun tauri
      build --debug`, run
      `src-tauri/target/debug/bundle/macos/Breathbar.app`, read
      `~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log`). Without the symbol, grouping still works: AC-3 runs the
      Chrome-like fixtures with `Responsible::Unsupported`.
- [x] AC-7: **Per-process accuracy, agent check (NFR-3).**
      1. Run `cargo test --release -- --ignored dump_footprints --nocapture`. It
         prints `FP <pid> <bytes>` for every readable process.
      2. Within 1 s, run `top -l 1 -stats pid,mem`. `top` is setuid root, and its
         `mem` column is the physical footprint (`man top`).
      3. A script parses both. Units are binary: K, M, G = 1024ⁿ.

      Pass: every process with ≥ 20 MiB in `top` is within ± 10%. The pre-spec
      experiment did this: 32 processes compared, 0 outside 10%. Record the count
      and the worst ratio in §7.
- [ ] AC-8: **Per-process accuracy, owner check (NFR-3).**
      1. Open Activity Monitor → Memory, View → All Processes.
      2. Run the AC-7 dump command.
      3. For the 5 largest processes the user owns, compare the "Memory" column with
         the dump. All must be within ± 10%.
      4. For one multi-process app (a browser), check that the sum of its processes
         in Activity Monitor is within ± 10% of the app row from
         `cargo test --release -- --ignored dump_snapshot --nocapture`.
- [x] AC-9: **Grouping, agent check.** `dump_snapshot` prints every row (key, name,
      `own_row`, pids) and, for every readable pid, its responsible pid and path.
      1. Run `cargo test --release -- --ignored dump_snapshot --nocapture`. A
         scratchpad script checks, mechanically: for every pid `p` whose
         responsible pid `r ≠ p` has a bundle that is **not** a dev host, `p` is in
         the same row as `r`. In particular every `Google Chrome Helper*` and
         `com.apple.WebKit.*` pid whose responsible pid is X is in X's row. Pass: 0
         violations; record the number of pids checked in §7.
      2. Write `run-yes.command` in the agent's scratchpad, containing
         `#!/bin/sh` and `exec yes > /dev/null`, `chmod +x` it, and run
         `open -a Terminal <scratchpad>/run-yes.command`. This goes through LaunchServices and
         needs no Automation permission (an `osascript … do script` would prompt
         for it).
      3. Run `dump_snapshot` again, then kill `yes` and close the Terminal window.

      Pass: a row named `yes` with key `own:exe:/usr/bin/yes` and `own_row = true`,
      and the Terminal row does not contain `yes`'s pid. Also from the same dump:
      the agent shell's own children (`cargo`, the test binary) are not in a
      "Claude Code" row.
- [x] AC-10: **CPU sanity, agent check.**
      1. The ignored test `busy_child_cpu` spawns `yes > /dev/null`.
      2. It refreshes twice, 2 s apart.
      3. It asserts that the child's raw CPU is between 80 and 110, and that the
         row's `cpu_pct` is within ± 2 points of `raw / logical_cpus`.
      4. It sends `SIGSTOP` to the child, refreshes twice more, 2 s apart, and
         asserts the child's raw CPU is < 1 on the second of those (the stale
         `cpu_usage()` bug of sysinfo read 0.2–0.3 for ever). Then it kills the
         child.

      Run with `cargo test --release -- --ignored busy_child_cpu`.
- [x] AC-11: **Cost, agent check (NFR-1).**
      `cargo test --release -- --ignored process_refresh_cost --nocapture` runs 10
      refreshes 2 s apart and prints the CPU time of each, from
      `getrusage(RUSAGE_SELF)` deltas.

      Pass, with ≥ 600 processes:
      - steady-state median ≤ 35 ms;
      - cold refresh plus name lookups ≤ 300 ms.

      Record the process count, median and max in §7.
- [x] AC-12: **No main-thread work, review check.**
      - `processes/` has no `MainThreadMarker`, `run_on_main_thread` or AppKit type.
      - `objc2-app-kit` is not used in it.
      - Every `NSBundle` call is inside `autoreleasepool`.
- [ ] AC-13: **Long-run memory, agent check.**
      1. Build release (`bun tauri build`) and start it with the 5 s process
         cadence forced:
         `BREATHBAR_FORCE_LEVEL=strained src-tauri/target/release/bundle/macos/Breathbar.app/Contents/MacOS/breathbar`
         (SPEC-0006: works in every build and sets `elevate_processes`). Keep the
         panel closed.
      2. At minute 5 run `top -l 121 -s 5 -pid <pid> -stats pid,cpu,mem` (10 min)
         and drop the first sample. Take the median `mem`.
      3. At minute 20 run the same command and take the median again.

      Pass: the second median is < 5 MB above the first. This shows no leak from
      the caches or missing autorelease pools. Record both medians (and the mean
      CPU of each window, an extra NFR-1 data point at the elevated cadence) in §7.
      (2026-12-20: passes at the 5 s cadence on a debug bundle; the release-build
      run is an **owner** step, §7.)
- [x] AC-14: **System bucket under compression, agent check (record only).**
      Run `dump_snapshot` once normally and once while
      `memory_pressure -l warn` holds the Mac at the warning level (stop it right
      after; it frees its memory on exit). Record `used`, Σ readable footprints,
      the bucket and the compressor size (`vm_stat`) for both in §7. Expected: the
      bucket shrinks, possibly to 0, under pressure (§6). There is no pass
      threshold; the numbers inform SPEC-0007.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1, AC-2 | unit tests in `paths.rs`, `hosts.rs` | yes (CI) |
| AC-3, AC-4 | `processes::tests`, `should_refresh_*` and `cpu_raw_*` tests in `mod.rs` | yes (CI) |
| AC-5, AC-6 | smoke tests in `mod.rs` / `ffi.rs`, run by `cargo test` on the macOS CI runner | yes (CI) |
| AC-7 | ignored test `dump_footprints` + a scratchpad script vs `top` | agent, manual run |
| AC-8 | Activity Monitor comparison | **Owner check** |
| AC-9 | ignored test `dump_snapshot` + a scratchpad check script + Terminal via `open -a Terminal` | agent, manual run |
| AC-10 | ignored test `busy_child_cpu` (including the `SIGSTOP` step) | agent, manual run |
| AC-11 | ignored test `process_refresh_cost` | agent, manual run |
| AC-12 | code review (`rg` for the forbidden names) | no |
| AC-13 | `top -l 121 -s 5` on the release app with `BREATHBAR_FORCE_LEVEL=strained` | agent, manual run |
| AC-14 | `dump_snapshot` with and without `memory_pressure -l warn` | agent, record only |

The ignored tests live in `ffi.rs` / `mod.rs` under `#[cfg(test)]`, so they need no
public API and no extra binary.

## 6. Risks and open questions

- **sysinfo's cost is mostly `KERN_PROCARGS2`.** It accounts for about 20 of the
  23 ms, and no `ProcessRefreshKind` turns it off in 0.40.5.
  - At the 5 s cadence that is ≈ 0.46% of a core, inside NFR-1 but a large share
    of the 1% budget.
  - **Contingency:** if the M1 NFR-1 measurement fails, replace sysinfo with a
    direct `proc_listallpids` + `proc_pid_rusage` loop (measured 3.8–5.7 ms for 716
    pids). CPU would then come from `ri_user_time + ri_system_time` deltas, which
    are in mach units: × `mach_timebase_info` (125/3 on Apple Silicon). The public
    types in §3.1 would not change.
  - This spec stays with sysinfo, as the shared M1 contract decided. sysinfo
    already handles enumeration and pid reuse (start times). The CPU-interval
    maths is Breathbar's own since the review (§3.3 step 5), so the contingency
    would reuse it unchanged.
- **Private SPI.** `responsibility_get_pid_responsible_for_pid` may disappear in a
  future macOS. Grouping then degrades to the path rules and the ppid walk
  (AC-3). Same-user XPC services launched by launchd would show as separate
  standalone rows. Acceptable, and logged once.
- **Dev-host list.** Needs care as apps are renamed (Cursor's cask is now
  `grok-build-app`).
  - Open: should Xcode be on it? Today a debugged app launched by Xcode through
    LaunchServices is its own responsible process anyway.
  - Open: should Claude desktop be on it? Its agent work runs through the
    Claude Code CLI host (`com.anthropic.claude-code`), which is on the list since
    the review: the CLI is a bundle's main executable and is the responsible
    process of the shells it runs.
  - Revisit both at the M1 exit with real use.
- **Own rows keyed by executable path** merge unrelated processes with the same
  binary, such as two `node` servers. That is readable ("node 2.1 GB") and FR-15
  expands it. SPEC-0014 must quit per pid (§3.5). Own rows never merge with
  standalone rows of the same binary (`own:` vs `exe:` keys, §3.1).
- **For SPEC-0014: an app row can hold pids the app did not launch.** Because a
  terminal-launched executable inside an app's bundle joins that app's normal row
  (§3.4 step 3), "Quit" on an app row cannot rely on the app's own
  `NSRunningApplication` terminate alone: SPEC-0014 must also quit, per pid, the
  row's pids that are not the app's own processes (for example the Xcode-toolchain
  `git` run from Terminal), where needed.
- **Terminal-launched apps and tools inside bundles (decision D9).** Under a dev
  host, an executable inside any `.app` goes into that app's normal row (the
  app's key, `own_row = false`) by the main-bundle rule, and only executables in
  no `.app` get their own row. One consequence: `git` and `clang` from Xcode's
  toolchain run in Terminal count in the Xcode row (`com.apple.dt.xcode`, merged
  with Xcode if it is open), consistent with Xcode being left off the
  host list. Command Line Tools binaries are in no `.app` and stay own rows. To
  make helpers of a terminal-launched app join it, `main_bundle` climbs out of a
  helper bundle unless the helper's parent directory is `Applications` (so
  Simulator in Xcode stays Simulator). That climbing rule is this spec's reading
  of "main-bundle rule" in D9.
- **XPC services under a dev host.** Responsibility passes from a client to its
  XPC services, so the `com.apple.WebKit.*` processes of a terminal-launched app
  (including Breathbar under `tauri dev`) name the terminal as responsible, and
  the SPI does not reveal which client asked. The D9 branch "join the responsible
  process's own row" therefore does not arise in practice, and all such processes
  share one own row per XPC executable. Accepted: it is a developer-only case and
  the row name ("com.apple.WebKit.WebContent") is honest.
- **Footprint vs Activity Monitor.** AC-7 compares against `top`, which reads the
  same kernel field, and the pre-spec run found 0 of 32 outside ± 10%. The owner
  check (AC-8) is still needed, because Activity Monitor rounds and refreshes on
  its own clock.
- **System bucket is a lower bound.** `phys_footprint` counts a process's
  compressed pages at their **uncompressed** size, while `used` counts the
  compressor at its **compressed** size. So under compression Σ readable footprints
  grows faster than `used`, `used − Σ` shrinks, and the bucket underestimates the
  system's share. It can saturate at 0 exactly when memory is tight (the AC-3
  saturation case). The UI labels it "about" (health model).
  - Measured at rest: Σ readable ≈ 5.44 GB against `used` ≈ 8.05 GB (vm_stat:
    app 4.52 + wired 2.34 + compressor 1.19), so the bucket was ≈ 2.6 GB. AC-14
    records it under `memory_pressure -l warn`.
  - Flagged for SPEC-0007 (§3.9): presence-only causes that require the bucket to
    be among the top consumers must not rely on it under pressure.
- **Clone per publish.** `AppState` is cloned with its `ProcessSnapshot` once per
  publishing wake (§3.1). Measured cost is expected to be tens of µs; if a profile
  shows otherwise, switch the field to `Option<Arc<ProcessSnapshot>>` together with
  SPEC-0004 and SPEC-0006.
- **Names refresh only on restart** (§3.6), because `NSBundle` caches each bundle
  for the life of the process.
- **First-sight CPU is 0** for processes born between refreshes (§3.3). With a
  30 s cadence, a short spike can be missed entirely. That is fine for M1's
  tooltip. The runaway rule (SPEC-0007) needs 5 min anyway.
- **Names follow system languages,** not Breathbar's override (§3.6). If the owner
  wants app names to follow the in-app language, that needs `NSBundle`
  localisation APIs per language. Deferred.
- **Bundle-id merge.** Two installs of one app share a row (§3.1).

## 7. Verification

Run on the test Mac (macOS 27, Apple Silicon, 10 logical CPUs, 16 KiB pages) on
2026-12-20. Release builds unless noted.

| AC | Result |
| --- | --- |
| AC-1 | Pass: 8 tests in `paths.rs` (main executable, Simulator in Xcode → `Simulator.app`, helper apps in Chrome and `X.app`, Electron under `node_modules`, Xcode's `usr/bin/git` → `Xcode.app`, zero/one/nested `.app`, `Foo.app` vs `Foo.app2`, file name and `.xpc`) |
| AC-2 | Pass: 3 tests in `hosts.rs`: all 18 ids in original, lower and upper case; `com.jetbrains.*` by prefix; `com.apple.dt.Xcode`, `com.anthropic.claudefordesktop`, `com.jetbrainsx.foo`, `com.jetbrains.` and `""` do not match |
| AC-3 | Pass: 18 table-driven tests (`tests.rs` 11, `host_tests.rs` 7) covering every listed case |
| AC-4 | Pass: `should_refresh_guard` (199 ms false, 200 ms and `None` true) and `cpu_raw_arithmetic` (1000 ms over 2000 ms → 50.0; unchanged → 0.0; no previous → 0.0; lower than previous → 0.0; zero interval → 0.0) |
| AC-5 | Pass: `footprint(own) = Read(n > 0)`, `footprint(1) = Unreadable`, `footprint(999 999) = Gone`; `sampler_smoke`: the guard refuses a refresh right after priming, then a refresh 250 ms later has readable > 0, unreadable > 0, the test's pid in a row and bucket ≤ used |
| AC-6 | Pass: `own_path_and_responsible_pid` (not `Unsupported`); debug bundle log: `responsibility SPI: available` at 12:11:27.819, 19 ms after `sampler: started` |
| AC-7 | Pass: `dump_footprints` (467 readable pids) vs `top -l 1 -stats pid,mem` (780 pids): 49 processes ≥ 20 MiB in `top`, **37** of them readable and compared (the other 12 belong to root or other users), **0** outside ± 10%, worst ratio **1.022** |
| AC-8 | **Owner check**, in the [owner checklist](../owner-checklist.md) |
| AC-9 | Pass: (1) **54** pids whose responsible pid is another process with a non-dev-host bundle, **0** violations (5 Chrome-helper/WebKit pids among them); (2) `yes` from `open -a Terminal run-yes.command`: row `own:exe:/usr/bin/yes`, `own_row = true`, pid 57354 with responsible pid 57340 (Terminal), and the Terminal row holds only `[57340]`; (3) the agent's own children are own rows (`own:exe:…/cargo`, `own:exe:/bin/bash`, `own:exe:/bin/zsh`, the test binary), and the "Claude Code" row (`com.anthropic.claude-code`) holds only the CLI's own pid |
| AC-10 | Pass: `busy_child_cpu`: raw **99.9** (one core), row `own:exe:/usr/bin/yes` `cpu_pct` **9.99** = raw / 10; after `SIGSTOP`, raw **0.00** on the second refresh |
| AC-11 | Pass: `process_refresh_cost` with **782** processes: steady-state CPU per refresh 19.0–25.8 ms, **median 21.1 ms** (budget 35), **max 25.8 ms**; cold (`new()` with its priming refresh + first refresh with 53 bundle name lookups) **78.1 ms** (budget 300) |
| AC-12 | Pass (review): no `MainThreadMarker`, `run_on_main_thread`, AppKit type or `objc2_app_kit` in `processes/`; the only `NSBundle` calls are in `bundle::read_meta`, inside `autoreleasepool` |
| AC-13 | Pass at the **30 s** cadence (release bundle binary started directly; `BREATHBAR_FORCE_LEVEL` arrives with SPEC-0006, so the 5 s cadence could not be forced yet and that run moves to SPEC-0006): `top -l 121 -s 5`, first sample dropped, 120 samples each. Minutes 5–15: median `mem` **22.0 MiB** (22–23), mean CPU **0.091%**; minutes 20–30: median **22.0 MiB** (22–23), mean CPU **0.077%**. Growth 0 MB (< 5 MB). The extra `refresh_memory_growth` test below covers the refresh count of the 5 s cadence. **5 s run still pending:** SPEC-0006 started it on 2026-12-20 (release bundle, `open -n --env BREATHBAR_FORCE_LEVEL=strained`), but the Mac went to idle sleep 2.5 min in, before the first `top` window; the 5 s cadence itself is shown by SPEC-0006 AC-23. **O-7 follow-up (2026-12-20/21), 5 s cadence on a debug bundle: pass, box stays open for the release build.** Run: `bun tauri build --debug` of `main` at `5052245`, started with `open -n` and `BREATHBAR_FORCE_LEVEL=strained` plus every data override pointing to a temp folder (`BREATHBAR_SETTINGS` with `onboarded: true` so no window opened, `BREATHBAR_SCAN_HOME`, `BREATHBAR_SCAN_CACHE`, `BREATHBAR_SCAN_DELAY_SECS=3600`, `BREATHBAR_DISK_HISTORY`, `BREATHBAR_NOTIFY_STATE`, `BREATHBAR_LOGIN_ITEM=off`); panel never opened; `caffeinate -i -w <pid>` held off idle sleep. Log: `tray: level forced to Strained`, then 365 `processes: refreshed` lines in 30.3 min (one every 5 s). `top -l 121 -s 5 -pid <pid> -stats pid,cpu,mem`, first sample dropped, 120 each: minutes 5–15 median `mem` **24 MiB** (24–25), mean CPU **0.78%** (max 1.7); minutes 20–30 median **25 MiB** (24–25), mean CPU **0.79%** (max 1.6). Growth **1 MiB** (< 5 MB; `top` rounds to 1 MiB and both windows flip between 24 and 25). CPU is a debug build's and is not an NFR-1 figure. **Still missing:** the AC asks for a **release** build. An agent cannot run one safely: in release builds `BREATHBAR_SETTINGS`, `BREATHBAR_DISK_HISTORY`, `BREATHBAR_LOGIN_ITEM` and `BREATHBAR_NOTIFY_STATE` are ignored (`#[cfg(debug_assertions)]`), so the app would use the owner's real settings and history and deliver live notifications (a permission prompt on a fresh bundle). **Owner:** either run the AC as written (quit the installed app, `open -n --env BREATHBAR_FORCE_LEVEL=strained /Applications/Breathbar.app`, keep the Mac awake, two `top` windows at minutes 5 and 20), or accept the debug-bundle result and amend the AC |
| AC-14 | Recorded (below) |

**AC-14, system bucket under compression** (`dump_snapshot`; compressor = `vm_stat`
"Pages occupied by compressor" × 16 KiB):

| Run | `used` | Σ readable footprints | Bucket | Compressor |
| --- | --- | --- | --- | --- |
| At rest | 8.18 GiB | 5.82 GiB | 2.36 GiB | 1.47 GiB |
| `memory_pressure -l warn` (level 2, reached after 30 s) | 12.13 GiB | 14.90 GiB | **0** | 6.47 GiB |

As expected (§6): under pressure Σ readable footprints exceeds `used`, so the
bucket saturates at 0. SPEC-0007 must not rely on it under pressure.

**In the app** (debug bundle, `open -n …/Breathbar.app`): the first
`processes: refreshed apps=375 readable=476 unreadable=317 took=37ms` came 1.16 s
after the priming refresh, in the same `ran [Fast,DiskFree,DiskAvailable,Processes]`
tick; then one every 30 s (`ran [Fast,Processes]`), `took=37ms` (debug build, wall).

**Extra, memory growth** (`refresh_memory_growth`, release): 240 refreshes back to
back after 20 warm-up ones (as many as AC-13's 20 minutes at 5 s): own footprint
6.31 MiB → 5.98 MiB (−0.33 MiB), 54 bundles cached. No growth.

Checks run from the worktree root: `bun install --frozen-lockfile`,
`bun run typecheck`, `bun run test` (39 tests), `bun run build`; in `src-tauri`:
`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked` (109 passed, 7 ignored; 41 passed and 5 ignored in `processes`); `bun tauri build --debug` and `bun tauri build`.

## 8. Implementation log

- **Done:**
  - `src-tauri/src/processes/`: `mod.rs` (types, `ProcessSampler`, `should_refresh`,
    `cpu_raw`, `start()`, AC-4 tests), `group.rs`, `paths.rs`, `hosts.rs`,
    `bundle.rs`, `ffi.rs`, `tests.rs` + `host_tests.rs` (AC-3), `live_tests.rs`
    (AC-5 smoke; ignored `dump_snapshot`, `busy_child_cpu`, `process_refresh_cost`,
    `refresh_memory_growth`; `dump_footprints` is in `ffi.rs`).
  - SPEC-0004 plug-in, kept minimal: `ProcessRunner::refresh` returns
    `Option<ProcessSnapshot>`; `execute` stores it in `AppState.processes` (only
    when `Some`, so a refused refresh keeps the previous snapshot) under the same
    lock as the sample, before the publisher runs; `worker::run` creates the
    sampler with `processes::start()` before `now` (on `Err`: `error!` log,
    `processes` stays `None`); `NoProcesses` removed; `FakeProcs` returns `None`.
    The scheduler is unchanged: its 1 s start delay already puts the first
    `Processes` job more than 250 ms after priming.
  - `state.rs`: `pub processes: Option<ProcessSnapshot>`. `lib.rs`: `mod processes;`.
  - Dependencies: `sysinfo = { version = "0.40.5", default-features = false,
    features = ["system"] }` (process enumeration, start times and CPU time; no
    rayon, no disk/network/GPU code). `objc2-foundation` gains the `NSBundle`
    feature (app names off the main thread). `libc` was already a direct
    dependency (SPEC-0004).
  - Code review fixes (2026-12-20):
    - `collect()` re-reads `proc_pidpath` for every cached pid whose footprint is
      `Read`, so a process first seen before its `exec` moves to the right row on
      the next refresh (§3.3 step 4). New ignored live test
      `exec_updates_the_cached_path`: spawns `sh -c 'sleep 0.5; exec /bin/sleep 5'`,
      primes (path `/bin/bash`, macOS's `/bin/sh` shim execs it), refreshes after
      1 s and asserts the same start time and path `/bin/sleep`. AC-11 re-run
      afterwards: 829 processes, steady median 27.6 ms, max 32.1 ms (budget 35),
      cold 69.3 ms, with other builds running on the machine.
    - `FakeProcs` returns queued `Option<ProcessSnapshot>` values; new worker test
      `a_refused_refresh_keeps_the_previous_snapshot` (`[Some, None]`) asserts that
      `AppState.processes` holds the first snapshot before each publish and in
      both published states.
    - `hosts.rs`: the AC-2 test checks `DEV_HOSTS` against a separate copy of the
      §3.5 table (same length, each id present), so a dropped or misspelled id
      fails.
    - `group.rs`: the parent walk is now `ancestors()` (an iterator, same rules)
      plus `find_map`. The AC-3 cycle case asserts that the walk visits 301 once
      and stops; the chain case pins the 32-hop bound (pid 408, 32 hops from the
      app, is in Chrome's row; pid 407, 33 hops, is not).
    - Each new test was checked to fail with its fix reverted. `cargo test
      --locked`: 113 passed, 8 ignored.
- **Problems → solutions:** see the
  [devlog](../devlog/2026-12-20-spec-0005-processes.md).
- **Follow-ups:**
  - SPEC-0006: consume `state.processes` in the tooltip; re-run AC-13 with
    `BREATHBAR_FORCE_LEVEL=strained` (5 s cadence).
  - SPEC-0011: icons; DTO; the bundle-id merge of two installs.
  - M1 exit: revisit Xcode and Claude desktop on the dev-host list (§6).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft. Pre-spec experiments on macOS 27.0.1: SPI present, 713 processes, cost per step, footprint vs `top`, `Info.plist` names vs `localizedName` off-main, dev-host ids from local `Info.plist` and Homebrew casks | Written from the shared M1 contract |
| 2026-12-20 | Contract refinements: key also falls back to bundle path and `name:<process>`; `top_by_memory`, `top_by_cpu` and `readable_cpu_pct` helpers; icons deferred to SPEC-0011 | Found while designing; recorded here and reported to the M1 contract owner |
| 2026-12-20 | Revised after independent review: CPU % from `accumulated_cpu_time()` deltas instead of sysinfo's stale `cpu_usage()` (finding 1); scheduling contract with SPEC-0004 (prime, first `Processes` ≥ prime + 250 ms, `Fast` before `Processes`, which `used_bytes`) (finding 0, D7); `com.anthropic.claude-code` added to the dev hosts (finding 2); terminal/IDE exception refined: inside another `.app` → that app by the main-bundle rule (which now climbs out of helper bundles), in no `.app` → own row, exact XPC rule (finding 3, D9); namespaced keys `own:`/`exe:`/`bundle:`/`name:` (finding 4); `Clone, Debug` derives, no `Arc` (finding 5); AC-9 made mechanical and Automation-free (finding 6); AC-13 uses `BREATHBAR_FORCE_LEVEL` in a release build and `top -l 121 -s 5` (finding 7, D8, D10); system bucket stated as a lower bound, AC-14 under pressure, flagged for SPEC-0007 (finding 8); doc-update list covers the AND condition and `.with_memory()` (finding 9); `NSBundle` cache documented, names refresh on restart, no cache clearing (finding 10); cadence follows `RenderOutcome.elevate_processes` (D1); AC-6 log check in a debug build (D10) | Independent review of the M1 specs and the central M1 decisions D1–D11 |
| 2026-12-20 | Cross-spec consistency pass | Terminal/IDE-attributed executables inside another app's bundle now go into that app's normal row (app key, `own_row = false`, merged with the running app); own rows only for executables outside any `.app` (§3.1 key 5, §3.4 step 3, §3.5, AC-3, §6 note for SPEC-0014); exact `processes: refreshed …` debug line (§3.3 step 7); AC-13 binary path `Contents/MacOS/breathbar`; roadmap M1 SPEC-0005 line added to the docs to update (icon cache → SPEC-0011/M3) |
| 2026-12-20 | Implementation deviations: (1) the AC-4 tests live in `mod.rs` but the AC-3 cases are split across `tests.rs` and `host_tests.rs`, and the ignored live tests (except `dump_footprints`, in `ffi.rs`) in `live_tests.rs`, to keep files under ~400 lines; (2) `Cargo.lock` also gains `ntapi` 0.4.3, sysinfo's Windows-only dependency, which is not compiled on macOS; (3) the XPC rule of §3.4 step 3 is applied to executables inside a `.xpc` bundle, looking one level up at the responsible process; (4) a responsible pid that is not in the enumeration (born mid-refresh) is added as a path-only `Gone` entry, so `group()` keeps the §3.2 signature; (5) `GroupTotals` also carries `readable_bytes`; (6) AC-13 ran at the 30 s cadence because `BREATHBAR_FORCE_LEVEL` comes with SPEC-0006, plus an extra in-process growth test; (7) `ProcessRunner::refresh` returns `Option<ProcessSnapshot>` (SPEC-0004 trait change) | Found while implementing |
| 2026-12-20 | Code review fixes: §3.3 step 4 re-reads `proc_pidpath` on every refresh of a readable pid (exec keeps pid and start time; the responsible pid stays cached); regression tests for the exec path (ignored live test), the worker keeping the previous snapshot on a refused refresh, the dev-host list against an independent copy of §3.5, and the parent walk's cycle stop and 32-hop bound (§8) | Code review of the SPEC-0005 implementation |
| 2026-12-20 | Changed by SPEC-0007 | `ProcessSnapshot` gains `logical_cpus: u32` (runaway in one-core units) and `present_system: Vec<(i32, String)>` (unreadable processes whose `proc_pidpath` file name is in `health::causes::PRESENCE_NAMES`, by pid); `processes::hosts` is public for the own-row frontmost rule |
| 2026-12-20 | Changed by SPEC-0011 | `ProcUsage` added: `AppUsage.processes` (pid, file name or sysinfo name, footprint, CPU of the whole Mac), sorted memory desc, CPU desc, pid asc; `AppState.processes_unavailable` set when `ProcessSampler::new()` fails |
| 2026-12-20 | Changed by SPEC-0014 | `ProcUsage` gains `start_secs` (sysinfo `start_time()` = `pbi_start_tvsec`), `via_host` (true exactly on the terminal/IDE exception's `main_bundle` arm: a process the app did not launch, §6), `ppid` (`RawProc.ppid`) and `main_exe` (path is `<row bundle>/Contents/MacOS/<file>`); `RawProc` gains `start`; `group::classify` returns `(Row, via_host)`; `processes::paths` is `pub` (the deny-list reuses `file_name`/`in_xpc_bundle`) | Quit and force quit (SPEC-0014 §3.2) |
| 2026-12-20 | O-7 follow-up: AC-13 re-run at the forced 5 s cadence on a debug bundle with temp data overrides and `caffeinate` (median 24 → 25 MiB, growth 1 MiB, pass); box stays open because the AC names a release build, which an agent cannot run without the owner's real data and a notification prompt; that run (or an AC amendment) is now an owner step. Status line names the open ACs | [Requirements sweep](../process/requirements-sweep-v1.0.md) item 3 |
| 2026-12-25 | Changed by [SPEC-0032](SPEC-0032-windows-linux-processes-and-quit.md) | Windows and Linux have their own samplers and rules for rows; they share `aggregate()`, `ProcessSnapshot` and the refresh guard with this spec. There `start_secs` holds the system's own start value, `via_host` is always false, and `main_exe` means that the process has a window that can be asked to close. On macOS nothing changes |
