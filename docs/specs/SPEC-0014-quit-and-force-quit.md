# SPEC-0014: Quit and force quit

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending) |
| Milestone | M4 |
| Requirements | FR-30, FR-31, FR-32, NFR-11, NFR-5 (the new controls), NFR-6 (strings), NFR-1 (no cost while closed) |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md) (hardened runtime, §6) |
| Related specs | SPEC-0015 (same SPEC-0011 rule 9 change, mute toggle in the expanded region; §3.1 item 2), SPEC-0024 (signature and entitlements; AC-14, §6 fallback) |
| Depends on | SPEC-0005 (`AppUsage`, keys, own rows, §6 note "pids the app did not launch"), SPEC-0009 (`panel_dto::build`, `get_snapshot`/`health:update`, `panel-store`, `viewEpoch`, `Button`, tokens, Esc rule, ACL rule), SPEC-0010 (suggestion slot, `ReasonDto.appKey`/`culprits`), SPEC-0011 (`ProcUsage`, `AppRowDto`, freeze, disclosure rows, `apps::build`), SPEC-0013 (`capabilities/settings.json` must not gain the command). Implemented after all M3 specs are merged. Independent of SPEC-0015; both touch `app-row.tsx` and SPEC-0011 rule 9 (same rule, §3.1 item 2), so the second to land rebases. AC-14 uses SPEC-0024's signing script once the project identity exists on this Mac (else an ad-hoc signature with hardened runtime, noted in §7, plus an owner re-check) |
| Branch / PR | `spec/0014-quit-and-force-quit` / #28 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

An app row in "Quem mais usa" gets **Sair**. After a plain-language confirmation
Breathbar asks the app to quit the normal way (`NSRunningApplication.terminate()`),
so an app with unsaved work shows its own "save?" dialog. If the app is still
running about 5 s later, the row offers **Forçar saída…**, which needs a second
confirmation that says unsaved work is lost. Rows that are plain processes (own
rows such as `node` or `yes`) get the same flow with `SIGTERM` and, confirmed,
`SIGKILL`, per pid. Finder, Dock, WindowServer, loginwindow, SystemUIServer,
Breathbar, macOS components and the "macOS (sistema)" row can never be quit. The
WebView sends only an app key; Rust resolves pids from its own snapshot and
re-checks owner, start time and the deny-list at the moment of acting. The
verdict card's "Sair do {app}" suggestion (UX §3.1, SPEC-0010's slot) opens the
same confirmation.

## 2. Scope

**In scope**
- Rust `src-tauri/src/quit/`: deny-list, quit planner, state machine, tracker,
  OS layer (`proc_pidinfo`, `kill`, `NSRunningApplication` on the main thread),
  the `quit_app { key, force }` command, its ACL.
- Contract additions to SPEC-0005/0011 (`ProcUsage.start_secs`,
  `ProcUsage.via_host`, `ProcUsage.ppid`, `ProcUsage.main_exe`) and SPEC-0011's `AppRowDto` (`canQuit`, `ownRow`, `quit`).
- React: quit controls in rows, confirmations, status lines, the verdict
  suggestion's `"quit"` arm, `Button` `danger` variant, `quit.*` strings.
- Tests for deny-list, planner, state machine, UI flow; a manual fixture app.

**Out of scope**
- Notification action buttons ("Sair do Docker", FR-52, later); "Não avisar
  sobre este app" in the expanded view (FR-51, SPEC-0015).
- Detecting "Not responding" (no public API, review §7): the force offer is
  time-based only.
- Quitting other users' or root processes; any privilege escalation.
- Relaunching apps, quitting several apps at once.

**Dependencies.** No new crate, no new npm package. `objc2-app-kit` feature
`NSRunningApplication` (already in its 0.3.2 default list, with `libc` for
`processIdentifier`) is added to the explicit list in `Cargo.toml`.

## 3. Design

### 3.1 What the user sees (UX §3.3, §6, NFR-11)

```text
│  🟦 Google Chrome  ███████  6,1 GB [Sair] ›│  ← hover shows [Sair]
│  ▾ Google Chrome   ███████  6,1 GB         │  ← expanded (keyboard path)
│     [Sair do Google Chrome]                │
│     Google Chrome Helper (Renderer)  1,2 GB│
│     Sair do Google Chrome? … [Cancelar] [Sair]   ← confirmation, in place of the bar
│     Google Chrome ainda está aberto. …           ← ~5 s later, still running
│     [Forçar saída…]  [Deixar aberto]       │
```

1. **Where.** App rows with `canQuit` only. Never on "Outros apps", "macOS
   (sistema)", or deny-listed rows (§3.3): deny-listed rows get no quit controls
   (no hover button, no action bar) and are otherwise unchanged.
2. **Two entry points, one flow.** (a) Pointer: hovering a row reveals a small
   **Sair** button at the row's end (`tabIndex=-1`, `aria-hidden="true"`: a
   pointer shortcut duplicating (b)); clicking it expands the row and opens the
   confirmation. (b) Keyboard and VoiceOver: the expanded region starts with an
   action bar holding **Sair do {app}** (a normal Tab stop). **(D)** SPEC-0011
   rule 9 becomes, in this spec and in SPEC-0015 §3.8 alike: **every app row is
   expandable**; the aggregate rows ("Outros apps", "macOS (sistema)") stay
   plain. Region order, top to bottom: the action bar or a confirmation (only if
   `canQuit`), then the process list (only if `processCount ≥ 2`, unchanged),
   then the mute toggle (SPEC-0015). Whichever spec lands first makes the rule
   change; the second rebases and adds its part of the region in that order.
   If this spec lands first, a row whose region would be empty (one process and
   no `canQuit`) stays plain until SPEC-0015 adds the toggle to it.
3. **Confirmation** (inline, replaces the action bar; no modal): title
   `quit.confirm.title`, one body sentence (rows whose quit asks the app itself,
   `quitAsksApp`, §3.2: `quit.confirm.app`; own rows and app rows with no app
   process to ask, e.g. Xcode's `git` run from a terminal with Xcode closed, or a
   row whose last request found no app, §3.5:
   `quit.confirm.processes.*` plus a list of up to 5 "name (pid)" lines and
   "e mais N processos", SPEC-0011's `apps.processes.more.*`; an app row with a
   non-empty `quitExtra` (§3.2: the `via_host` pids the graceful path will
   `SIGTERM`, §3.4) shows `quit.confirm.app` and then `quit.confirm.processes.*`
   with the same list format for those pids, so the user sees every process
   that gets `SIGTERM`), then
   **[Cancelar]** and **[Sair]**. **Focus goes to Cancelar**; Enter right after
   opening therefore cancels. Esc cancels (the handler stops propagation, so the
   panel stays open, SPEC-0009 §3.7) and returns focus to the trigger. Nothing is
   sent until **Sair** is activated. While the call is in flight both buttons are
   `aria-disabled` and do nothing (no double send); not `disabled`, which would
   drop the keyboard focus in WebKit, so it could not go back to the trigger.
   **Sair** and the trigger ignore the second and later clicks of a multiple
   click (`event.detail > 1`; keyboard clicks have 0): a status line moves the
   buttons, so a fast click could confirm a list nobody has read. The quit
   confirmation **closes** when its row leaves the snapshot (a frozen row,
   SPEC-0011 rule 8): its list no longer follows the processes. The force
   confirmation stays: it acts only on the pids of the first request (§3.5).
4. **Status** under the row name, in a `role="status"` element (polite; one
   message per phase change, not per snapshot): `quitting` "Saindo…";
   `stillRunning` the text above plus **[Forçar saída…]** and **[Deixar
   aberto]**; `forcing` "Encerrando…"; `failed` "Não consegui encerrar {app}.
   Tente pelo Monitor de Atividade."; `done` "{app} fechou." (`quit.done`).
   **End of a quit and the freeze (SPEC-0011 rule 8).** Focus is in the section
   during a quit, so the order is frozen and a row missing from the snapshot keeps
   its last `AppRowDto`, which still says `quitting`/`forcing`. Two rules close
   that gap: (a) when the tracker sees all targets gone, Rust keeps a `Done`
   marker for the key for `DONE_HOLD` (10 s, §3.5), so a snapshot that still
   lists the row (the process snapshot lags the tracker) shows `quit: done` and
   no Sair; (b) on the frontend, a frozen row that is missing from the snapshot
   and whose last phase was `quitting`, `forcing` or `done` is shown as `done`.
   In both cases the `role="status"` element replaces "Saindo…"/"Encerrando…"
   with `quit.done` once, and the row shows no quit controls. The row leaves the
   list when the freeze ends (SPEC-0011 rule 8) or, unfrozen, when the snapshot
   drops it.
5. **Force confirmation**: title `quit.force.title`, body `quit.force.body`
   ("Tudo o que não foi salvo nele será perdido."), **[Cancelar]** (focused) and
   **[Forçar saída]** in the `danger` variant. Offered only in `stillRunning`
   or `failed`; Rust enforces the same (§3.5).
6. **Deixar aberto** hides the force offer for that key until the panel hides
   (local only). The Rust entry expires on its own (§3.5).
7. **Errors** from the command show one line in the same status element
   (`quit.error.*`); the row returns to idle. `noApp` (§3.5) says that quitting
   again shows the processes. The confirmation does **not** reopen by itself, so
   the list is always opened, and confirmed, on purpose.
8. **Verdict suggestion** (SPEC-0010 §3.6 slot): `suggestionFor(report, apps)`
   returns `{ kind: "quit", key, name }` when `reasons[0].dimension` is `memory`
   or `cpu`, the culprit key is `reasons[0].appKey ?? reasons[0].culprits[0]?.key`
   (non-null), that culprit has no `cause`, and `apps` is `ready` with a row of
   that key whose `canQuit` is true. Button: `Sair do {app}`, **provisionally
   the secondary variant** (quitting is the user's call). UX §3 calls it "one
   primary suggestion", so secondary versus primary is an owner judgement item
   (AC-19); the UX spec changes only if the owner keeps secondary. Activating it opens the
   same confirmation inside the verdict card; status lines appear there too.
   Storage keeps its `{ kind: "storage" }` arm.
9. **Home view.** All local state (confirmation open, dismissed, errors) lives in
   `quit-store` and is cleared on `panel:hidden`, so a confirmation never
   survives a hide. Rust's phase does survive, so reopening the panel after the
   app's save dialog took focus shows "ainda está aberto" (§3.5).

### 3.2 Contract additions (SPEC-0005 / SPEC-0011)

```rust
// processes/mod.rs, SPEC-0011's ProcUsage gains:
pub start_secs: u64,  // sysinfo start_time() = proc_bsdinfo.pbi_start_tvsec (sysinfo 0.40.5 macos/process.rs:467)
pub via_host: bool,   // joined this app row through the terminal/IDE exception (SPEC-0005 §3.4 step 3)
pub ppid: Option<i32>, // RawProc.ppid (group.rs:36), copied; lets the planner tell a gui pid's descendants (§3.4, §3.5)
pub main_exe: bool,    // RawProc.path is <row's bundle_path>/Contents/MacOS/<file>; predicts GUI pids for quit_extra (below)
```

- `RawProc` gains `start: u64` (already read in `collect`); `ppid` already
  exists there (`processes/mod.rs:216`, `None` for pids read only by
  `proc_pidpath`). `group::classify`
  returns `(Row, via_host)`; `via_host` is true exactly on the branch "terminal/IDE
  exception → executable inside another `.app` → `app_row`" (`group.rs`, the
  `main_bundle` arm). These are the pids "the app did not launch" (SPEC-0005 §6).
- `AppRowDto` (SPEC-0011 §3.3) gains, additively:

```rust
pub can_quit: bool,              // deny::check(..).is_none() && quit != Some(Done)
pub own_row: bool,               // AppUsage.own_row
pub quit_asks_app: bool,         // plan::predicts_gui: an app row with a `main_exe` pid, unless its last request found no app (§3.5); picks the confirmation copy
pub quit: Option<QuitPhaseDto>,  // from the tracker; null when idle
pub quit_extra: Vec<ProcessRowDto>, // app rows only: predicted `via_extra` pids (below), ≤ 5; count in quit_extra_count
pub quit_extra_count: u32,
#[serde(rename_all = "camelCase")]
pub enum QuitPhaseDto { Quitting, StillRunning, Forcing, Failed, Done }
```

- `quit_extra` is computed in `build` (pure) by the same rule as the planner's
  `via_extra` (§3.4), with the GUI set predicted instead of asked from AppKit:
  a predicted GUI pid is a target with `main_exe` (ProcUsage holds no path,
  so `group` sets the flag while it still has `RawProc.path`). The planner still uses the real `gui` set;
  if its `via_extra` holds a pid not in the shown list, the command signals
  only the intersection with the row's shown list and logs `quit: extra
  mismatch=<n>` (counts only), so nothing gets `SIGTERM` that the user was not
  shown. Own rows and app rows with no `main_exe` pid (`quit_asks_app` false)
  list every pid instead (§3.1 item 3).
- `quit_shown: Vec<(i32, u64)>` (`#[serde(skip)]`, never sent): pid and start time
  of every process that the row's confirmation names (`plan::shown`: `quit_extra`
  without the cut at 5, or every process). `build` fills it next to the fields the
  user sees, and the tracker keeps it for the command (§3.5 "What the panel
  shows").
- `apps::build` gains `quit: &QuitInputs` (`phases: HashMap<String, QuitPhase>`,
  `no_app: HashSet<String>` (§3.5), `deny: DenyContext`); SPEC-0009's `build` gains the same argument and passes it
  through (SPEC-0009 §3.1 allows a builder parameter). `build` stays pure.
- TS mirror in `ipc.ts`: `AppRowDto` gains `canQuit`, `ownRow`, `quitAsksApp`,
  `quit: QuitPhase | null`, `quitExtra`, `quitExtraCount`. Fixtures gain the fields; `snapshot-quit.json` (new)
  has one row in each phase (`done` included), a deny-listed row and an own row
  with 3 pids. `can_quit` is false while the phase is `done`.

### 3.3 Deny-list (`quit/deny.rs`, pure; FR-32)

```rust
pub struct DenyContext { pub self_key: String, pub self_pid: i32 }
pub enum DenyReason { Listed, SelfApp, SystemPath, SharedService }
pub fn check(key: &str, bundle_path: Option<&Path>, pids: &[i32], ctx: &DenyContext) -> Option<DenyReason>;
```

Rules, any match denies:
1. **Listed (FR-32)**: key ∈ `com.apple.finder`, `com.apple.dock`,
   `com.apple.systemuiserver`, `com.apple.loginwindow` (each read from the app's
   `Info.plist` on this Mac, 2026-12-20); or the executable file name of an
   `exe:`/`own:exe:`/`name:`/`own:name:` key, or the stem of a `bundle:` key, is
   `Finder`, `Dock`, `SystemUIServer`, `loginwindow` or `WindowServer`.
   WindowServer runs as `_windowserver` (uid 88 here), so it never forms a row;
   it is listed anyway. loginwindow runs as the user (uid 501 here), so its
   entry matters.
2. **SelfApp**: key = `app.config().identifier` lower-cased
   (`io.github.guilhermeeng99.breathbar`; tauri-utils 2.11.1 `Config.identifier`),
   or `pids` contains `std::process::id()` (covers `tauri dev`'s own row).
3. **SystemPath (D)**: the bundle path, or the executable path of an
   `exe:`/`own:exe:` key, starts with `/System/`, `/usr/libexec/`, `/usr/sbin/`
   or `/sbin/`, **except** when, after an optional cryptex prefix
   (`/System/Volumes/Preboot/Cryptexes/<name>/` or `/System/Cryptexes/<name>/`,
   `<name>` one path segment), the remainder starts with `System/Applications/`
   or `System/Library/CoreServices/Applications/` (Notes, Mail, Screen
   Sharing… stay quittable). The cryptex form matters for **Safari**: since
   Ventura it runs from the App cryptex; on this Mac `/Applications/Safari.app`
   is a symlink to `../System/Cryptexes/App/System/Applications/Safari.app`,
   `/System/Cryptexes/App` is itself a symlink to
   `/System/Volumes/Preboot/Cryptexes/App`, and `ps -axo comm` and
   `realpath` give `/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app/…`
   (the form `proc_pidpath`, so SPEC-0005's `bundle_path`, returns; checked
   2026-12-20). Cryptex content outside those prefixes stays denied (e.g.
   `/System/Cryptexes/App/usr/libexec/SafariLaunchAgent`). The rule catches
   Control Center, Spotlight, same-user daemons (`photoanalysisd`, `cloudd`)
   that launchd would restart anyway, and repeats rule 1 for Finder and Dock.
   `/usr/bin/` stays allowed (a `yes` from Terminal).
4. **SharedService**: an own row whose executable is in an `.xpc` bundle
   (`paths::in_xpc_bundle`), e.g. the shared `com.apple.WebKit.WebContent` own
   row of terminal-launched apps (SPEC-0005 §6): quitting it hits several apps.
5. Any pid ≤ 1 (launchd).

"macOS (sistema)" and "Outros apps" are not `AppRowDto`s, so they have no key to
quit; the command refuses any key not in the snapshot (§3.5).

### 3.4 Planner (`quit/plan.rs`, pure)

Input: the row (`key`, `own_row`, `bundle_path`), its live targets (§3.6 filter)
`Target { pid, start_secs, via_host, ppid }`, the set `gui` of target pids that
are the app's own `NSRunningApplication` instances, and `force`.

`gui` membership (decided on the main thread, §3.6): `NSRunningApplication::
runningApplicationWithProcessIdentifier(pid)` is `Some` **and** its
`bundleIdentifier` lower-cased equals the key (bundle-id keys) or, for
`bundle:` keys, `canon(bundleURL path) == canon(bundle_path)`. `canon` is
`std::fs::canonicalize` (resolves symlinks such as `/Applications/Safari.app`
and `/System/Cryptexes/App`, measured above) followed by stripping a leading
`/System/Volumes/Data` (the Data-volume firmlink form, which `canonicalize`
does not rewrite); a path that fails to canonicalise is compared as is. Own
rows never have GUI members. Measured: XPC helpers also have an
`NSRunningApplication` (`com.apple.dock.extra`, `com.apple.WebKit.WebContent`,
accessory policy), and Electron renderers have none, so the bundle match is
required.

**Descendant of a gui pid**: a target whose `ppid` chain, followed through the
row's targets only (at most `MAX_PPID_HOPS` = 32 hops, the bound `group.rs:13` already uses), reaches a
`gui` pid. A `None` ppid ends the chain (not a descendant).

**Graceful signal list** (`via_extra`): the `via_host` targets that are not in
`gui` and are not descendants of a `gui` pid. For an app run from a terminal or
IDE (`electron .`, a dev build of an Electron app), SPEC-0005 puts every pid of
the row, the GUI pid and its renderers included, on the `main_bundle` arm, so
all are `via_host`; without this rule the renderers (and the GUI pid) would get
`SIGTERM` next to `terminate()` and could lose unsaved state before the save
dialog appears (FR-30). What is left is processes the app did not start, such as
a toolchain `git` run in the same terminal; they are named in the confirmation
(§3.1 item 3).

| Case | Graceful (`force = false`) | Force (`force = true`) |
| --- | --- | --- |
| App row, `gui` non-empty | `terminate()` each `gui` pid; `SIGTERM` each `via_extra` target; every other target (the app's helpers and renderers, `via_host` or not) untouched, they exit with the app | `forceTerminate()` each live `gui` pid; `SIGKILL` each live force target that is not `gui` (§3.5: the signalled pids and their descendants, not every pid of the row); after 3 s, `SIGKILL` any `gui` pid still alive (re-checked, below) |
| App row, `gui` empty and none predicted (`quitAsksApp` false: no executable in `Contents/MacOS`, e.g. tools of an app that is closed) | `SIGTERM` each target; the confirmation listed them all (§3.1 item 3) | `SIGKILL` each live target |
| App row, `gui` empty but predicted (`quitAsksApp` true: a background agent or a command-line program in `Contents/MacOS`) | `SIGTERM` only the shown pids; none shown → `noApp`, nothing signalled. Either way the next confirmation of the row lists every process, and the row above applies (§3.5 "Rows with no app") | `SIGKILL` each live force target (§3.5: the shown pids and their descendants); not reachable when none was shown |
| Own row | `SIGTERM` each target, never the host app (SPEC-0005 §3.5) | `SIGKILL` each live target |

The 3 s escalation exists because `forceTerminate()` was observed to deliver
`SIGTERM` (scratch fixture: exit status 143 = 128 + 15, macOS 27): an app that
handles `SIGTERM` could survive it. It runs on a one-shot named thread
(`quit-escalate`), only after a confirmed force. **Immediately before each
`kill(pid, SIGKILL)`** the thread re-runs the §3.6 filter for that pid with its
recorded `start_secs` (not a zombie, `pbi_start_tvsec == start_secs`,
`pbi_uid == getuid()`) and skips any pid that fails it, so a pid recycled during
the 3 s is never signalled.

### 3.5 State machine and tracker (`quit/machine.rs` pure, `quit/tracker.rs`)

`QuitTracker`, managed state: one mutex over the entry per row key, `no_app` and the
record of what the panel shows (both below). Never locked while `AppState` is
locked. `Entry { targets: Vec<Target>, watched: Vec<i32>,
sent_at: Instant, forced_at: Option<Instant>, done_at: Option<Instant> }`.
`targets` are all live targets of the row at graceful time (with `start_secs`
and `ppid`); `watched` is the subset that decides "still running" and bounds the
force:
- **App row with `gui` non-empty**: the `gui` pids plus the signalled
  `via_extra` pids (§3.4). Other pids of the row do not count: login-item
  helpers (`Contents/Library/LoginItems/*.app`, which SPEC-0005's main-bundle
  rule folds into the main row), launchd agents inside the bundle (Docker's
  backend, updaters) and menu-bar helpers may outlive the GUI by design.
- **App row with `gui` empty, or own row**: every target (unchanged).

"Still running" means any `watched` pid passes the §3.6 filter. **Force
targets** are the `watched` pids plus their descendants among `targets` (ppid
chain as in §3.4), each re-checked by the §3.6 filter now; never pids that
appeared later, never a helper outside that set.

Transitions: idle → (confirmed Sair) `Quitting` → (≥ 5 s, alive) `StillRunning`
→ (confirmed force) `Forcing` → (≥ 5 s, alive) `Failed`; any phase → `Done`
when all `watched` pids are gone; `Done` → removed after `DONE_HOLD`;
`StillRunning`/`Failed` → removed after 120 s.

- `phase(entry, alive, now) -> Option<QuitPhase>` (`alive` counts `watched`
  pids): `done_at = Some(t)`: `now − t < DONE_HOLD` → `Done`, else `None`
  (removed); `alive == 0` → set `done_at = now`, `Done`; `forced_at = Some(t)`:
  `now − t < FORCE_GRACE` → `Forcing`, else `Failed`; otherwise
  `now − sent_at < FORCE_AFTER` → `Quitting`, else `StillRunning`. Entries in
  `StillRunning`/`Failed` are removed `EXPIRE` after their last action.
  Constants in `machine.rs`: `FORCE_AFTER = 5 s` (FR-31 "~5 s"),
  `FORCE_GRACE = 5 s`, `ESCALATE_AFTER = 3 s`, `DONE_HOLD = 10 s` (covers the
  process snapshot's lag: SPEC-0005 §3.8 samples every 2 s while the panel is open, so a stale row lasts at most one or two snapshots),
  `EXPIRE = 120 s`. `apps::build` ignores phases of keys absent from the
  snapshot; the frontend handles those (§3.1 item 4).
- **Force guard (Rust, not only UI):** `force = true` is accepted only when an
  entry exists for the key in `StillRunning` or `Failed`; otherwise
  `Err(tooEarly)` and nothing is signalled. A request (either mode) for a key in
  `Done` returns `Ok(gone)` without acting.
- A graceful request for a key in `Quitting`/`Forcing` returns `Ok(sent)` without
  acting (idempotent); in `StillRunning`/`Failed` it re-sends and resets `sent_at`.
- **What the panel shows bounds what a request may signal.** For each row of the
  last snapshot that went to the panel, the tracker keeps `Shown { asks_app,
  procs }`: which text its confirmation has, and the `(pid, start_secs)` pairs it
  names. It is replaced as a whole **after** a snapshot was sent (or returned by
  `get_snapshot`), and only by a higher `seq`, the rule by which the panel accepts
  snapshots. The process data in `AppState` can be newer than the panel, so a
  graceful request uses it only through that record:
  - a row whose confirmation listed its processes (own row, tools of a closed app,
    row with no app): the targets are the listed processes that are still in the
    row. One that joined later is not a target, not in the tracker entry, and so
    not a force target either;
  - a row with the app text: unchanged, except that the `via_extra` pids must have
    been listed;
  - a row that the last snapshot does not have: `Err(failed)`, no OS call.

  A force does not use the record: its targets come from the entry.
- **Rows with no app.** An executable in `Contents/MacOS` predicts an app, but
  only AppKit knows: a command-line program in a bundle (Homebrew's Python,
  `Python.app/Contents/MacOS/Python`) or an agent that launchd starts from there has
  no `NSRunningApplication`. The tracker keeps `no_app`, the row keys for which
  AppKit found no app last time. A graceful request on a row that showed the app
  text adds the key when the GUI job ran and found none, and any request that
  finds one removes it. A main-thread timeout is no answer and changes nothing.
  The next snapshot has `quitAsksApp` false for these rows, so their
  confirmation lists every process. A second request sent before that snapshot
  is answered `noApp` again and signals nothing, because the record above still
  has the app text. After a `noApp` answer the command publishes the current
  data again (`panel_feed::republish`), so the list is there at once instead of
  at the next sample. AppKit is still asked on every request: if the row has an
  app by then (a script that opened a window), the app gets `terminate()` and can
  ask about unsaved work. All of this lives in memory only.
- **Refresh, only while the panel is shown** (NFR-1): `QuitSource::inputs`,
  through `quit::view_with`, checks each entry's targets (§3.6, a few
  `proc_pidinfo` calls), drops finished and expired entries and returns the
  phases. `get_snapshot` and the visible `health:update` path (SPEC-0009 §3.2)
  call it outside the `AppState` lock and pass the result to `build`. While hidden
  nothing runs; a reopen refreshes.

### 3.6 OS layer (`quit/os.rs`) and the command

**Target filter** (each pid, at plan time, on refresh, and immediately before each escalation `SIGKILL`, §3.4):
`proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &mut proc_bsdinfo, size)` (libc 0.2.192
`apple/mod.rs:669`, `:4014`, `:5512`) must succeed, with `pbi_status != SZOMB`,
`pbi_start_tvsec == start_secs` (pid reuse guard) and `pbi_uid == getuid()`
(same user only). Pids failing the uid check are counted as not owned; failing
the others, gone.

**Command** (`commands.rs` → `quit::quit_app`):

```rust
#[tauri::command]
pub async fn quit_app(app: AppHandle, state: State<'_, SharedAppState>,
                      tracker: State<'_, QuitTracker>, key: String, force: bool)
    -> Result<QuitOutcome, QuitError>;
#[serde(rename_all = "camelCase")] pub enum QuitOutcome { Sent, Gone }
#[serde(rename_all = "camelCase")]
pub enum QuitError { Denied, UnknownApp, NotOwned, TooEarly, NoApp, Failed }
```

1. Read the row's `Shown` record (§3.5). Brief `AppState` lock: find the
   `AppUsage` with `key` in `processes`; copy `own_row`, `bundle_path`, and the
   pids that the record allows, with `start_secs`/`via_host`/`ppid`. None →
   `Err(unknownApp)`. Unlock.
2. `deny::check` → `Err(denied)` (logged at `warn!`: the UI never offers it).
3. Force guard (§3.5). A graceful request with no record → `Err(failed)`. Filter
   targets (§3.6): none alive → `Ok(gone)`; all alive ones not owned →
   `Err(notOwned)`.
4. If the row can have GUI members (not own row, has `bundle_path`), one
   `app.run_on_main_thread` job (tauri 2.13.1 `app.rs:586`) classifies and calls
   `terminate()`/`forceTerminate()` (objc2-app-kit 0.3.2
   `NSRunningApplication.rs:232`, `:240`, `:254`; the class is `Send + Sync`,
   `:84`, but AGENTS.md keeps AppKit on the main thread). The job returns the
   acted-on pids over a `std::sync::mpsc` channel; the command waits in
   `tauri::async_runtime::spawn_blocking` with `recv_timeout(2 s)` (SPEC-0011
   §3.4 pattern). Timeout → `Err(failed)`.
5. `libc::kill(pid, SIGTERM | SIGKILL)` for the planner's signal list (`ESRCH`
   counts as gone; `EPERM` as not owned).
6. Nothing sent (every `terminate()` false and no signal delivered) →
   `Err(noApp)` for a graceful request whose predicted app AppKit did not find
   (§3.5), else `Err(failed)`. Otherwise update the tracker → `Ok(sent)`.
7. One `info!` line: `quit: force=<bool> gui=<n> signalled=<n> gone=<n>`. No
   keys, names or paths (SPEC-0001 logging rule).

The WebView sends only `key` and `force`; it can never name a pid or a path.
**ACL:** `build.rs`'s `AppManifest` gains `"quit_app"`;
`capabilities/main.json` (window `main`) gains `allow-quit-app`. No other
capability file grants it (SPEC-0013's `settings.json` does not). CSP unchanged.
Registered in `generate_handler!`; `QuitTracker` managed in `setup`.

### 3.7 Frontend

| File | Lines | Content |
| --- | --- | --- |
| `src/lib/quit-flow.ts` + test | < 150 | pure: `display(local, phase, dismissed)` and `reduce(local, event)` (§3.8) |
| `src/stores/quit-store.ts` + test | < 100 | per key `{ step, origin: "row" \| "verdict", error, dismissed }`; `closeMissing(rows)` called by `panel-store.accept()` (§3.1 item 3); `reset()` called by `panel-store.resetView()` |
| `src/app/sections/top-apps/quit-controls.tsx` + test | < 200 | hover button, action bar, confirmations, status line |
| `src/app/sections/verdict/quit-suggestion.tsx` + test | < 80 | the `"quit"` arm of the suggestion slot |
| `src/lib/ipc.ts` | +25 | `quitApp(key, force)` → `invoke("quit_app", { key, force })`, `QuitOutcome`, `QuitError`, DTO fields |
| `src/components/ui/button.tsx` | +10 | `variant: "danger"` |

- **`danger` variant** (SPEC-0009 §3.10 addition): background
  `--bb-chip-critical-bg`, text `--bb-chip-critical-fg` (6.0 / 6.3, already in
  `tokens.test.ts`), 1 px `--bb-fg` border under `prefers-contrast: more`. No
  new token. Used only for **Forçar saída**; **Sair** is `secondary`.
- Hover reveal is CSS (`li:hover .quit-hover`), with opacity transition on
  `--bb-duration` (0 under reduced motion). Hit targets `--bb-hit`; text in
  `rem`. Status line in `text-secondary`, `--bb-fg` (failed: `--bb-level-critical`
  text plus the word, never colour alone).
- Section markup (SPEC-0011 §3.6) adds inside each `canQuit` `<li>`:
  `<button class="quit-hover" tabindex="-1" aria-hidden="true">`, and in the
  expanded region `<div role="group" aria-label="Ações de {app}">` with the
  action bar or confirmation, and `<p role="status">`. The confirmation is a
  `role="group"` labelled by its title (`aria-labelledby`), body as
  `aria-describedby`.

### 3.8 UI state machine (`quit-flow.ts`)

Local step per key: `idle → confirm → sending → idle` (or `→ error`), and
`idle → confirmForce → sending → idle`. Events: `open`, `openForce`, `cancel`,
`escape`, `confirm`, `resolved(outcome)`, `rejected(error)`, `dismiss`.
`display()` combines it with Rust's phase: a local `confirm*` or `sending` step
wins; otherwise the phase (`quitting`, `stillRunning` unless dismissed,
`forcing`, `failed`, `done`); otherwise idle. `display()` also takes
`missing: boolean` (the row is a frozen row absent from the snapshot) and the
last phase seen for the key: `missing` with a last phase of `quitting`,
`forcing` or `done` displays `done`. `done` shows `quit.done` and no controls.
`openForce` is ignored unless the phase is `stillRunning` or `failed`.
`resolved("gone")` shows `quit.error.gone` once.

### 3.9 Strings (`locales/pt-BR.json`, `locales/en.json`)

| Key | pt-BR | en |
| --- | --- | --- |
| `quit.hover` | Sair | Quit |
| `quit.action` | Sair do {app} | Quit {app} |
| `quit.actionsLabel` | Ações de {app} | {app} actions |
| `quit.confirm.title` | Sair do {app}? | Quit {app}? |
| `quit.confirm.app` | O app vai fechar normalmente. Se tiver algo sem salvar, ele mesmo vai perguntar. | The app will close normally. If anything is unsaved, the app itself will ask. |
| `quit.confirm.processes.one` | O Breathbar vai pedir para este processo encerrar: | Breathbar will ask this process to end: |
| `quit.confirm.processes.other` | O Breathbar vai pedir para estes {count} processos encerrarem: | Breathbar will ask these {count} processes to end: |
| `quit.confirm.cancel` / `.ok` | Cancelar / Sair | Cancel / Quit |
| `quit.status.quitting` | Saindo… | Quitting… |
| `quit.status.stillRunning` | {app} ainda está aberto. Se ele estiver pedindo para salvar, responda na janela dele. | {app} is still open. If it's asking to save, answer in its window. |
| `quit.status.stillRunningProcesses` (`quitAsksApp` false) | {app} ainda tem processos em execução. | Some processes of {app} are still running. |
| `quit.status.forcing` | Encerrando… | Ending… |
| `quit.status.failed` | Não consegui encerrar {app}. Tente pelo Monitor de Atividade. | Couldn't end {app}. Try Activity Monitor. |
| `quit.done` | {app} fechou. | {app} has closed. |
| `quit.force.open` | Forçar saída… | Force quit… |
| `quit.force.keepOpen` | Deixar aberto | Keep open |
| `quit.force.title` | Forçar a saída do {app}? | Force {app} to quit? |
| `quit.force.body` | Tudo o que não foi salvo nele será perdido. | Anything unsaved in it will be lost. |
| `quit.force.ok` | Forçar saída | Force quit |
| `quit.error.gone` | {app} já fechou. | {app} has already closed. |
| `quit.error.denied` | O Breathbar não fecha este app. | Breathbar doesn't close this app. |
| `quit.error.notOwned` | Este app é de outro usuário do Mac. | This app belongs to another user of this Mac. |
| `quit.error.failed` | Não consegui pedir para {app} sair. | Couldn't ask {app} to quit. |
| `quit.error.noApp` | {app} não tem um app aberto para responder. Use Sair de novo para ver os processos que vão encerrar. | {app} has no open app to answer. Use Quit again to see the processes that will end. |
| `quit.processLine` | {name} (processo {pid}) | {name} (process {pid}) |

`unknownApp` shows `quit.error.gone`; `tooEarly` logs `console.error` and shows
`quit.error.failed` (unreachable from the UI). Pid numbers stay out of every
sentence except the own-row list (UX §6: technical detail only where it helps
tell processes apart). Parity is checked by SPEC-0006's test.

## 4. Acceptance criteria

"Debug bundle" as in SPEC-0011 §4. Results and screenshots go in §7. Once
SPEC-0015 is in, a debug bundle stays in notification dry run with an in-memory
ledger unless `BREATHBAR_NOTIFY_LIVE=1` and `BREATHBAR_NOTIFY_STATE` are set
(SPEC-0015 §3.6); these checks set neither, so AC-11's 3 GB fixture or AC-12's
`yes` never posts a banner or touches the real `notify-state.json`. A release
bundle (AC-14) has no debug hooks and is `Live` with the real settings and
notification state, like any normal launch of Breathbar; the check is short,
changes no setting, and §7 notes any banner that appears. **Owner
check** items go to the [owner checklist](../owner-checklist.md).

- [x] AC-1: `deny` tests: each FR-32 bundle id and each listed executable name
      (incl. `WindowServer`, `own:exe:…/loginwindow`, `bundle:…/Dock.app`) is
      denied; Breathbar by identifier and by own pid; pid 1; `/System/…`,
      `/usr/libexec/…`, `/usr/sbin/…` paths denied; `/System/Applications/Notes.app`,
      `/System/Library/CoreServices/Applications/Screen Sharing.app`,
      `com.google.chrome`, `own:exe:/usr/bin/yes`, `own:exe:/opt/homebrew/bin/node`,
      Safari's real bundle path
      `/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app` and
      its `/System/Cryptexes/App/System/Applications/Safari.app` form allowed;
      `/System/Cryptexes/App/usr/libexec/SafariLaunchAgent` denied; an own row of
      a `.xpc` executable denied.
- [x] AC-2: `plan` tests, all three table rows of §3.4 in both modes: helpers of
      a GUI app are not signalled gracefully; `via_extra` pids get `SIGTERM`; (a)
      a pid that is both `gui` and `via_host` gets only `terminate()`; (b) a
      `via_host` renderer whose parent is the gui pid (and its child, two hops)
      gets no signal on the graceful path; an own row of 3 pids gets 3
      `SIGTERM`s and no `terminate()`; force sends `SIGKILL` to non-GUI force
      targets and schedules escalation for GUI ones; the escalation skips a gui
      pid whose start time changed (or that became a zombie or another uid's)
      before it fires, with no `kill` call for it. `canon` tests: a symlinked
      bundle path and a `/System/Volumes/Data/…` path equal their canonical forms.
- [x] AC-3: target-filter tests (injected `proc_pidinfo`): other uid → not owned;
      different start time → gone; zombie → gone; all gone → `Ok(gone)`.
- [x] AC-4: `machine` tests: phases at 0, 4.99 and 5.0 s; all `watched` gone →
      `Done`, then removed at `DONE_HOLD`; a request in `Done` returns `gone`
      with no OS call; forcing → failed at `FORCE_GRACE`; expiry at 120 s; force
      refused (`tooEarly`, no OS call) when idle or `Quitting`; graceful repeat
      in `Quitting` acts once; force targets exclude pids not in the entry; an
      app row whose login-item or agent helper (not gui, not `via_extra`, not a
      gui descendant) outlives the GUI reaches `Done`, not `StillRunning`, and
      that helper is not in the force targets.
- [x] AC-5: command tests with a fake OS trait: denied and unknown keys make no OS
      call; `QuitError`/`QuitOutcome` serialise to `"denied"`, `"tooEarly"`,
      `"sent"`, …; the signature takes only `key` and `force` from JS.
- [x] AC-6: `panel_dto::apps` tests: `canQuit`, `ownRow`, `quitAsksApp` (false for
      an own row and for an app row with no main executable), `quit` phases in
      camelCase JSON; `quitExtra` for a terminal-run Electron row (main
      executable and renderers `via_host`, plus an unrelated `via_host` `git`)
      lists only `git`; a `via_extra` pid missing from that predicted list is
      not signalled by the command (AC-5 fake OS); `snapshot-quit.json` and every existing fixture round-trip
      and type-check against `ipc.ts`.
- [x] AC-7: Live test (`#[ignore]`, agent): a spawned `sleep 600` is ended by
      the graceful path; a spawned `sh -c 'trap "" TERM; sleep 600'` survives
      `SIGTERM`, reports `StillRunning` at 5 s, and is gone after force. With an
      injected `gui` set (the fake main-thread classifier) naming one spawned
      `sleep 600` as the GUI and a second unrelated `sleep 600` (ppid not the
      gui pid) as a bundle helper in the same entry, ending the first gives
      `Done` while the second still runs, and the second is never signalled
      (the test kills it itself at the end).
- [x] AC-8: `quit-flow.test.ts`: every (local step × phase × dismissed) cell of
      §3.8, `done` included; `missing` with last phase `quitting`/`forcing`/`done`
      displays `done`, with last phase `stillRunning`/`failed` or none does not;
      `openForce` ignored in `quitting`.
- [x] AC-9: component tests (hold whichever of SPEC-0014 and SPEC-0015 lands
      first): no quit controls on deny-listed, "Outros apps" and system rows;
      hover button is `aria-hidden` with `tabIndex -1`; a `canQuit` one-process
      row is expandable and its region starts with the action bar (followed by
      the process list when `processCount ≥ 2`, and by the mute toggle once
      SPEC-0015 is in); opening the confirmation focuses Cancelar;
      Enter then cancels with no `invoke`; Esc cancels, keeps the panel
      (`hide_panel` not called) and refocuses the trigger; a double click on Sair
      sends one `quit_app`; an app row with `via_extra` pids lists them in the
      confirmation; the force button appears only for `stillRunning`/
      `failed` and sends `force: true` after its own confirmation; home-view
      reset clears an open confirmation; **focus stays in the row while the app
      exits**: the row's status changes from "Saindo…" to "{app} fechou." once,
      both when the next snapshot still lists it with `quit: done` and when the
      frozen row is missing from the snapshot, and no Sair is shown; the verdict
      shows "Sair do {app}" for a memory reason with a quittable culprit and not
      for a culprit with a cause, the system bucket, a denied row or storage.
- [x] AC-10: `build.rs` and `capabilities/main.json` gain `quit_app` /
      `allow-quit-app` and nothing else; `capabilities/settings.json` does not
      grant it (`rg`); CSP unchanged;
      `rg "forceTerminate|libc::kill" src-tauri/src --glob '!**/*tests.rs' --glob '!**/tests/**'`
      matches only `quit/os.rs` (test files such as `processes/live_tests.rs:122`,
      SPEC-0005's `SIGSTOP`, and `quit/live_tests.rs` are excluded).
- [ ] AC-11: Debug bundle, **unsaved changes (roadmap M4 exit)**: the fixture
      app `scripts/manual/quit-fixture.swift` (< 80 lines, built with `swiftc`
      into a temporary `QuitFixture.app` under the scratch directory, launched
      with `open`) allocates and touches enough memory to rank in the top five
      of the **memory** view (default 3 GB, set by its first argument; the agent
      checks with `ps -o rss` and the panel that it is listed, raising the
      amount if needed), refuses to quit and shows its own "Salvar alterações?"
      alert when Breathbar quits it (screenshot). Reopening the panel ≥ 5 s
      later shows "ainda está aberto" and **Forçar saída…**; the confirmed force
      ends it within 5 s. If the fixture still cannot reach the top five, the
      check may go through the verdict suggestion instead, with
      `BREATHBAR_FORCE_LEVEL=strained` (SPEC-0007 §3.10: the forced reason
      carries the real memory culprits, so the fixture must be the first one;
      raise its allocation until it is); §7 says which path was used. (The
      verdict suggestion no longer exists since SPEC-0025, 2026-12-21: only the
      row path is left.)
      **Safety rule for every manual AC:** the agent activates Sair or force only
      on rows of processes it spawned itself (the fixture, `yes`, its own
      `cargo build`), never on the owner's apps.
- [ ] AC-12: Debug bundle: `yes > /dev/null` from Terminal → row "yes" →
      Sair → confirm: the process is gone within 4 s and Terminal is still
      running; `cargo build` processes (an own row of several pids) list
      "rustc (processo N)" lines in the confirmation.
- [ ] AC-13: Debug bundle, keyboard only: Tab to a row, Enter expands, Tab to
      "Sair do …", Enter, focus on Cancelar (screenshot), Esc cancels and the
      panel stays open, a second Esc closes it.
- [ ] AC-14: a release bundle with **hardened runtime** (TCC Automation
      decisions are keyed to the code signature). Which signature is decided by
      whether the project identity exists, not by whether SPEC-0024 has merged:
      - **Identity present**: `scripts/sign-local.sh` (SPEC-0024 §3.5) succeeds
        without any keychain prompt (its 60 s probe passes) → use that bundle
        (`--debug` instead if AC-11 needed a debug-only hook; same designated
        requirement, SPEC-0024 AC-9).
      - **Otherwise** (SPEC-0024 not merged, the owner step not done, or the
        script stops on "identity not in your keychain" / "keychain prompt
        pending"): a plain `bun tauri build` is **not** enough, since with no
        identity tauri does not sign and the bundle keeps the linker's ad-hoc
        signature without the runtime flag (SPEC-0024 §3.1 item 3). Copy it to
        the session scratchpad and re-sign the copy
        `codesign --force --deep -s - --options runtime`; check
        `codesign -dv` shows `flags=0x10002(adhoc,runtime)`; launch it with
        `open -n`; after the check `lsregister -u` the copy and delete it.
        §7 records that the TCC result is keyed to an ad-hoc cdhash, and an
        owner-checklist line asks for AC-14 again on the project-signed bundle
        once the identity exists.
      AC-11's graceful quit works and no Automation (Apple Events) prompt
      appears. If a prompt appears, the agent does **not** answer it (approving a
      system permission prompt is the owner's job): it records the prompt in §7
      with a screenshot, adds an owner-checklist item, and leaves §6's fallback
      decision to the owner before Done.
- [ ] AC-15: NFR-1: with the panel closed 5 min after a quit, the log has no
      `quit:` line and `QuitSource::inputs` has no caller outside `get_snapshot` and the
      visible emit path (`rg`).
- [ ] AC-16: Debug bundle launched with `-AppleLanguages '(en)'`: confirmation,
      status and force texts are English.
- [ ] AC-17: **Owner check**: a real app with unsaved work (TextEdit with
      "Perguntar se deseja manter as alterações ao fechar documentos" on, or Pages)
      shows its own save dialog after Sair.
- [ ] AC-18: **Owner check** (VoiceOver): the action bar, confirmation title and
      body, Cancelar/Sair, and the status line are read; the hover button is not.
- [ ] AC-19: **Owner check** (judgement): copy tone, the chevron now on every
      app row, the danger button in light, dark and more contrast. (Dropped
      2026-12-21, SPEC-0025: secondary versus primary style for the verdict
      "Sair do {app}" suggestion; the button is gone.)
- [x] AC-20: rows with no app (§3.5), from `ProcUsage` rows through the DTO, the
      command (fake OS) and the tracker, for a terminal-run Python in a bundle:
      the first request returns `noApp` with no signal; **a second one before
      any snapshot was built does the same**; the next snapshot has
      `quitAsksApp` false; the request after it sends `SIGTERM` to every pid of
      the row and to nothing else; if they ignore it, `stillRunning` at 5 s and
      the force ends them. A request that finds an app clears the mark; a
      main-thread timeout does not set it; a row with some shown pids signals
      only those and is marked too. `"noApp"` is the wire name.
- [x] AC-23: only what the panel listed (§3.5): for an own row, a row of tools and
      a row with no app, a process that joins the row between the snapshot and
      the request gets no signal, neither from the quit nor from the force after
      it, and one with a listed pid but another start time does not either; a new
      terminal tool next to an app is not signalled; a row that has left the
      snapshot cannot be quit with an older list (`failed`, no OS call), while its
      force still works. `panel_feed` records a snapshot only once it was sent, and
      never replaces a record with an equal or lower `seq`.
- [x] AC-21: `noApp` in the UI: the status line says to quit again, the
      confirmation is closed and stays closed when the snapshot with
      `quitAsksApp` false arrives, and the next confirmation lists the processes.
- [x] AC-24: the confirmation in the UI: it closes, with the focus on the row's
      button and nothing sent, when the row leaves the snapshot, and the force
      confirmation does not; while the call is in flight its buttons are
      `aria-disabled`, not `disabled`, and the focus returns to the trigger after
      `noApp` even if a snapshot arrived first; the second and third click of a
      multiple click neither confirm nor open anything.
- [ ] AC-22: **Owner check**: Homebrew's `python3` running a script in Terminal,
      through the two confirmations to the end of the process.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 … AC-5 | `cargo test` in `quit/tests.rs` (fake OS trait, injected clock) | yes |
| AC-6 | `cargo test` in `panel_dto/apps.rs`; fixture round-trip; `tsc` | yes |
| AC-7 | `cargo test -- --ignored quit::live` | agent |
| AC-8, AC-9 | Vitest | yes |
| AC-10, AC-15 | file reads, `rg`, log grep | agent |
| AC-11 … AC-14, AC-16 | bundles on screen, screenshots, `ps` | agent |
| AC-17 … AC-19, AC-22 | owner checklist | owner |
| AC-20 | `cargo test` in `quit/tests_no_app.rs` | yes |
| AC-23 | `cargo test` in `quit/tests_shown.rs` and `panel_feed_tests.rs` | yes |
| AC-21, AC-24 | Vitest | yes |

## 6. Risks and open questions

- **`forceTerminate()` delivers `SIGTERM`** in the scratch experiment (macOS 27;
  an `NSAlert`-blocked fixture exited with status 143). Hence the 3 s `SIGKILL`
  escalation under the same confirmation. If AC-7/AC-11 show it is `SIGKILL` on
  some systems, the escalation is a no-op.
- **Apple Events and the hardened runtime.** `terminate()` sends a quit event.
  Scratch check: an ad-hoc signed driver with `--options runtime` and no
  `com.apple.security.automation.apple-events` entitlement quit the fixture with no
  prompt. AC-14 repeats it on a hardened-runtime bundle: the project signature
  when the identity exists (`sign-local.sh` runs without a prompt), else an
  ad-hoc re-sign with `--options runtime` plus an owner re-check on the project
  signature later, since TCC keys Automation decisions to the signature. Fallback if
  a prompt or failure appears (owner decision; the agent never answers the
  prompt): either (a) the entitlement route, which follows SPEC-0024 §3.6 and
  its table ("entitlements added only by the spec that needs them"): add
  `src-tauri/Entitlements.plist` with `com.apple.security.automation.apple-events`,
  set `bundle.macOS.entitlements` in `tauri.conf.json`, add
  `NSAppleEventsUsageDescription` to `src-tauri/Info.plist` (merged into the
  bundle's), update `scripts/check-signature.sh`'s entitlement check (SPEC-0024
  §3.7 check 4 expects no `<key>` today) and amend SPEC-0024's "no
  entitlements" statements (§3.6 "No entitlements file", the §3.7 check, the
  `hardenedRuntime: true`, no entitlements table row) in a SPEC-0024 §9 row; or (b) send `SIGTERM` to GUI apps
  (loses the save dialog for some apps, so not preferred).
- **SystemPath rule (D)** goes beyond FR-32's list: same-user system daemons in
  the top list get no Sair. Safer by default (NFR-11); revisit if the owner wants
  them quittable.
- **Start-time granularity** is 1 s (`pbi_start_tvsec`); a pid reused within the
  same second as the original start is not detected. Negligible on macOS, which
  does not reuse pids quickly.
- **Processes started after the confirmation** are not targeted. Until 2026-12-25
  this held only for processes newer than Rust's own data, which is newer than the
  panel (§9). What is left is the time between a snapshot reaching the WebView and
  React drawing it, a few milliseconds.
- **Which pids decide "still running" (rule, §3.5).** For an app row with GUI
  instances, only the GUI pids and the signalled `via_extra` pids are watched,
  and a force reaches only those plus their ppid descendants. Bundle helpers
  that outlive the GUI by design (login items, in-bundle launchd agents,
  menu-bar helpers) neither keep the row in "ainda está aberto" nor get
  `SIGKILL` (launchd may restart them, and the user never saw them named). For
  an app row without GUI instances, or an own row, every target is watched, as
  before. A helper that keeps the app's row visible after `Done` simply stays
  in the list with Sair available again after `DONE_HOLD`.
- **Graceful list excludes GUI descendants (§3.4).** A terminal-run Electron
  app's renderers are `via_host` but descend from the GUI pid, so they get no
  `SIGTERM`; a renderer whose ppid is unknown (`None`, pid read only through
  `proc_pidpath`) is treated as not a descendant and would be signalled and
  named in the confirmation. Accepted: rare, and visible to the user. The
  confirmation's list is a prediction (`main_exe` stands in for AppKit's GUI
  set, which needs the main thread); the command never signals a pid outside
  that list, so a wrong prediction can only leave a process unsignalled, never
  signal one the user was not shown.
- **The first confirmation of a row with no app (§3.5)** still says that the app
  will close normally, once per row and per run of Breathbar (or again after the
  row had an app). It ends nothing it did not list. Accepted: knowing it before
  would mean asking AppKit, on the main thread, about every predicted pid for every
  snapshot of the open panel, for a few command-line programs.
- **An app that is still starting, or has just exited** and left helpers behind, may
  not be in AppKit, so a quit in that moment marks its row. The next confirmation
  then lists its processes, but the app still gets `terminate()` (AppKit is asked
  again), and that clears the mark.
- **Path canonicalisation.** `bundle:` GUI matching canonicalises both sides
  (symlinks, cryptex, `/System/Volumes/Data` firmlink form); the deny rule 3
  accepts both cryptex spellings without touching the file system, so
  `deny.rs` stays pure.
- **`Done` hold of 10 s**: if the user relaunches the same app within 10 s, its
  row shows "fechou." and no Sair until the hold ends. Accepted.
- **Fixture visibility (AC-11).** A small alert app does not reach the top five
  by itself, so the fixture allocates memory; on a Mac with much more memory in
  use by other apps the amount is raised, or the verdict path is used.
- **Panel closes when the app's save dialog takes focus** (resign-key hide). By
  design the phase lives in Rust and is shown on reopen; local confirmations do
  not survive a hide (NFR-11).
- **Expiry at 120 s** may hide a still-running app's force offer; Sair works again
  and re-arms it.

**Docs to update in the implementation PR**
- `docs/architecture/overview.md`: IPC row `quit_app { key, force }` (was
  `{ pid, force }`); layout `quit/` instead of quit in `apps.rs`.
- `docs/architecture/metrics-collection.md` "Quitting apps": key-based command,
  `forceTerminate` observation and escalation (with its re-check), SystemPath
  rule with the cryptex exception, watched pids, "those pids".
- SPEC-0005 §9 and SPEC-0011 §9: `ProcUsage.start_secs`/`via_host`/`ppid`,
  `AppRowDto` fields (`quit: done` included), expandable rule (every app row,
  shared with SPEC-0015; skip if SPEC-0015 already recorded it), rule 8's
  interaction with a finished quit (§3.1 item 4). SPEC-0009 §3.1 (`build` argument), §3.10 (`danger`).
  SPEC-0010 §3.5 (`suggestionFor` returns a tagged object, `"quit"` arm).
- UX spec §3.3 (expanded action bar, chevron on every app row), and §3.1 only
  if the owner keeps the secondary variant (AC-19).
- Roadmap M4 checkbox, devlog, `CHANGELOG.md`, owner checklist (AC-17…AC-19),
  `docs/specs/README.md`.

## 7. Verification

Machine: macOS 27, 16 GB, 2026-12-20. No screen control was granted, so no
click or key press reached the panel: every AC that activates Sair is an
owner check (exact steps in the [owner checklist](../owner-checklist.md)).

| AC | Result |
| --- | --- |
| AC-1 | Pass: `quit::tests::deny_list` (every FR-32 id and name, `own:exe:…/loginwindow`, `bundle:…/Dock.app`, WindowServer, self by key and pid, pid 1, `/System`, `/usr/libexec`, `/usr/sbin`, both Safari cryptex paths allowed, `SafariLaunchAgent` denied, `.xpc` own row denied; Notes, Screen Sharing, Chrome, `yes`, `node` allowed) |
| AC-2 | Pass: `graceful_plan`, `force_plan`, `escalation_skips_reused_zombie_and_foreign_pids` (start time changed, zombie, other uid: no `kill`), `canon_paths` (symlinked bundle, `/System/Volumes/Data/…`) |
| AC-3 | Pass: `target_filter` (injected `BsdInfo`), `bsd_info_of_own_and_missing_pid` (real call), `not_owned_gone_and_timeouts` (all gone → `Ok(gone)`, other uid → `notOwned`) |
| AC-4 | Pass: `phases_over_time` (0, 4.99, 5.0 s; forcing → failed at 5 s; expiry at 120 s; `Done` held, removed at 10 s), `guards`, `own_row_graceful_then_force` (force `tooEarly` idle and in `Quitting` with no OS call, repeat acts once, `Done` → `gone` with no OS call), `gui_app_with_outliving_helper` (helper outlives the GUI → `Done`, never in the force targets; a pid that appeared later is not either) |
| AC-5 | Pass: `denied_and_unknown_make_no_os_call` (and every `QuitError`/`QuitOutcome` wire name); `commands::quit_app` takes only `key: String, force: bool` from JS |
| AC-6 | Pass: `panel_dto::apps::tests::quit_fields` (camelCase, `quitExtra` of a terminal-run Electron row lists only `git`, `done` → `canQuit` false, absent keys ignored); `gui_app_with_outliving_helper` (unshown `via_extra` pid not signalled); `fixtures_round_trip` with `snapshot-quit.json`; `tsc` |
| AC-7 | Pass: `cargo test --locked -- --ignored quit::live`: 3 passed (`sleep 600` ended gracefully; `trap "" TERM` shell `StillRunning` at 5 s and gone after force; injected GUI `sleep` ended → `Done` while the unrelated `sleep` ran unsignalled, then killed by the test). No leftover processes |
| AC-8 | Pass: `quit-flow.test.ts`, 48 cells plus the `missing` cases and `openForce` per phase |
| AC-9 | Pass: `quit-controls.test.tsx` (12) and `quit-suggestion.test.tsx` (6). Enter on Cancelar is simulated as the click it triggers (jsdom has no default button activation) |
| AC-10 | Pass: `build.rs` + `quit_app`, `capabilities/main.json` + `allow-quit-app`, nothing else; `settings.json` unchanged; `tauri.conf.json` (CSP) unchanged; the `rg` matches only `src-tauri/src/quit/os.rs` |
| AC-11 | Part (agent): `scripts/manual/quit-fixture.swift` built in the scratchpad, launched with 3 GB (`ps` RSS 3.08 GB): the real panel lists **QuitFixture first in Memória**, with a chevron (screenshot, not committed: it shows the owner's app names). The quit itself needs a click: owner check. Fixture ended by the agent with `kill -9` |
| AC-12, AC-13 | Owner checks (clicks, key presses) |
| AC-14 | Owner check: no project identity on this Mac (`security find-identity -v -p codesigning`: 0), and release builds were out of scope for this run; no Automation prompt was triggered by the agent |
| AC-15 | Part: `rg "quit::view"` → only `panel_feed::quit_inputs` (since 2026-12-25 `QuitSource::inputs`), called from `get_snapshot` and `emit_for` (the visible emit path) and never when hidden (`hidden_builds_and_emits_nothing` panics if it were); a bundle run with the panel opened and closed had no `quit:` line. The 5 min after a real quit is the owner's (AC-11) |
| AC-16 | Part: `snapshot-quit.json` fixture, `-AppleLanguages '(en)'`: "Quitting…", "Stuck is still open. If it's asking to save, answer in its window.", "Ending…", "Couldn't end Failed App. Try Activity Monitor." (red), "Done App has closed."; pt-BR run shows the pt-BR texts. Confirmation and force texts in English are covered by Vitest (en); on screen: owner |
| AC-17…AC-19 | Owner checks |
| AC-20 | Pass (2026-12-25): `quit::tests_no_app` (5 tests); without the mark three of them fail, and without the clearing the last-answer test fails. Premise checked on this Mac: a `python3` (Homebrew 3.15) started for the check runs from `Python.app/Contents/MacOS/Python`, and `runningApplicationWithProcessIdentifier` returns nil for it |
| AC-21 | Pass (2026-12-25): `quit-controls.test.tsx`, `quit-flow.test.ts` |
| AC-22 | Owner check |
| AC-23 | Pass (2026-12-25): `quit::tests_shown`, `panel_feed::tests::the_record_follows_what_was_sent`; without the filter, the start time, the check of an absent row, or the replacement as a whole, a `tests_shown` test fails; recording before the send, an older `seq`, or no record from `get_snapshot` fails the `panel_feed` one |
| AC-24 | Pass (2026-12-25): `quit-confirm.test.tsx` (3 tests), one failing without each part. jsdom keeps the focus on a disabled button, so the test drops it as WebKit does; the click count (`detail`) of a real multiple click was not checked in the real panel |

## 8. Implementation log

- **Layout.** `quit/{mod,deny,plan,machine,os}.rs`, tests in `quit/tests.rs`
  (deny, plan, filter, escalation; holds the fake OS), `quit/tests_command.rs`
  (machine and `execute`), `quit/live_tests.rs`. `commands::quit_app` delegates
  to `quit::run`.
- **Command body** is `quit::execute(os, tracker, row, deny, force, now)` over
  the `QuitOs` trait (`ProcOs` filter and `kill` + the main-thread GUI job), so
  every step is tested without AppKit. The GUI job classifies and calls
  `terminate()`/`forceTerminate()` in one main-thread job (inline when already
  on the main thread, else `run_on_main_thread` + `recv_timeout(2 s)`);
  `execute` runs in `spawn_blocking`.
- **Deviations / decisions not spelled out in the spec:**
  1. pid ≤ 1 (rule 5) reports `DenyReason::Listed` (the enum has no own variant).
  2. The command's "shown" set is the whole predicted `via_extra` set (the ≤ 5
     listed lines plus the "e mais N" it counts), or every pid of the row when
     `quitAsksApp` is false, recomputed from Rust's current snapshot.
  3. `quitExtra` is empty when no target has `main_exe` (no predicted GUI pid);
     the command then follows the table's "`gui` empty" row. Such rows kept the
     app copy until 2026-12-24, which promised that the app would ask about
     unsaved work; they now list their processes (`quitAsksApp`, §9).
  4. `QuitInputs` are built by one helper, `panel_feed::quit_inputs`, used only
     by `get_snapshot` and `panel_feed::emit_for` (the publisher's visible
     path); `emit_live`/`snapshot_for` take it as a closure so hidden and
     fixture paths never refresh the tracker.
  5. Local `sent` flag and `seen` event in `quit-flow`: after `Ok(sent)` the row
     reads "Saindo…" until a snapshot carries a phase (the same-`seq`
     `get_snapshot` would be dropped); a frozen row that vanishes after `sent`
     reads `done`. Answers that arrive after a hide are dropped (store epoch).
  6. The `role="status"` line sits under the row name outside the collapsible
     region, so a collapsed row still shows and announces it; the region (the
     old process-list id, `aria-controls`) holds the "Ações de {app}" group and
     the process list. Status lines show where the flow started (row or
     verdict), never both.
  7. Expandable = `canQuit` or a quit phase or ≥ 2 processes, so a one-process
     row keeps its button (and focus) at `done`.
  8. After a confirmation closes, focus returns to its trigger, or to the row's
     button when there is none (after Sair), so focus stays in the row.
  9. Hover **Sair** overlays the bar column on row hover (owner judgement, AC-19).
  10. `Button` takes `ref` (`ComponentPropsWithRef`) and dims when disabled;
      `processes::paths` became `pub` for the deny-list.
  11. `QuitTracker` wraps `Arc<Mutex<…>>` so the command moves a clone into
      `spawn_blocking`; the escalation thread uses the AppKit-free `SysProcs`.
- **Code review fixes (2026-12-20):**
  1. A request sent from `stillRunning`/`failed` no longer reads as that old
     phase: `Local.sentFrom` keeps the row's phase at `confirm`, `seen` clears
     `sent` only for a different phase, and while `sent` a stale
     `stillRunning`/`failed` displays `forcing` (force) or `quitting`
     (graceful). The force offer no longer returns before Rust's new phase
     (a second force would have hit `tooEarly` → "Não consegui…"). Tests:
     `quit-flow.test.ts`, `quit-controls.test.tsx`.
  2. The main-thread job is cancellable (`os::run_gated`): an atomic gate
     (pending → running | cancelled) shared by the queued closure and the
     waiter. On the 2 s timeout the waiter cancels it, so a job that starts
     late calls neither `terminate()` nor `forceTerminate()`, and
     `Err(failed)` always means no AppKit call; a job that started in time is
     waited for. Test: `late_main_thread_job_acts_on_nothing`.
  3. When the confirmation predicted a GUI set (`plan::predicts_gui`, carried
     as `RowInfo.gui_predicted`) but AppKit finds none, `plan::graceful`
     signals only the shown pids (count-only `mismatch` log) instead of every
     target; with none shown the request fails (§6: never signal a pid outside
     the shown list). Deviation 3 still covers rows with no predicted GUI pid.
     Tests: `graceful_plan_predicted_gui_missing`,
     `predicted_gui_missing_signals_only_shown`.
- **Rows with no app, and the record of what was shown (2026-12-25, §3.5):**
  `quit/tracker.rs` holds `QuitTracker` (`entries`, `no_app`, `shown`, behind one
  mutex). `panel_feed::emit_live` and `snapshot_for` take a `QuitSource` (tracker
  and deny context), build the snapshot from its `inputs` and record it after it
  went out, so the tests cover that wiring without Tauri. `quit::row_info` reads
  the record before it locks `AppState` (never both). `plan::predicts_gui`,
  `predicted_extra` and `shown` take `no_app` where they took `own_row`: an own
  row, or a marked one. Replaces deviation 2's "recomputed from Rust's current
  snapshot" and the `failed` answer of code review fix 3. Tests:
  `quit/tests_no_app.rs`, `quit/tests_shown.rs`.
- **Fixture app:** `scripts/manual/quit-fixture.swift` (58 lines): 3 GB touched
  with varied data, a "documento sem salvar" window, and
  `applicationShouldTerminate` running a "Salvar alterações?" alert that
  cancels unless "Não salvar" is chosen.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M4 planning. Decisions: key-based `quit_app { key, force }` (no pids from JS); Rust-owned tracker so the force offer survives the panel hiding; force allowed only by Rust after terminate + 5 s; GUI instances matched by bundle id/URL, helpers left to exit with their app, `via_host` pids and own rows signalled per pid; deny-list widened with system paths and shared XPC own rows; every quittable row expandable (keyboard path), hover button as pointer shortcut; inline confirmations focused on Cancelar; `danger` button variant from existing tokens; `ProcUsage` gains `start_secs`/`via_host` |
| 2026-12-20 | Revised after independent review | (1) Deny rule 3 allows `/System/Applications/` and `/System/Library/CoreServices/Applications/` after an optional cryptex prefix, so Safari (App cryptex, `/System/Volumes/Preboot/Cryptexes/App/...`, verified on this Mac) is quittable; cryptex `usr/libexec` agents stay denied; `bundle:` GUI matching canonicalises both paths (symlinks, `/System/Volumes/Data`); AC-1 cases. (2) Graceful signal list is `via_extra`: `via_host` targets not in `gui` and not descended from a gui pid (`ProcUsage.ppid` added), so terminal-run Electron renderers and the GUI pid get no `SIGTERM`; the app-row confirmation lists them from a predicted `AppRowDto.quitExtra` (`ProcUsage.main_exe` predicts GUI pids) and the command signals only pids that were shown; AC-2 cases. (3) For app rows with GUI instances, "still running" and the force are limited to `watched` pids (gui + `via_extra`) and their descendants; outliving login-item/agent helpers neither block nor get killed; AC-4/AC-7 cases, §6 rule. (4) Finished quits vs SPEC-0011 freeze: Rust `Done` phase held `DONE_HOLD` = 10 s (no Sair), frontend shows `quit.done` "{app} fechou." for a `done` or missing frozen row; AC-8/AC-9 cases. (5) Rule 9 aligned with SPEC-0015 §3.8: every app row expandable, region order action bar/confirmation → process list → mute toggle; deny-listed rows get no quit controls; SPEC-0015 in Related and header (second to land rebases). (6) AC-11 fixture allocates memory (default 3 GB) to reach the memory top five, verdict path as fallback; agent quits only processes it spawned. (7) AC-10 `rg` excludes test files. (8) Escalation re-runs the §3.6 filter before each `SIGKILL`; AC-2 case. (9) AC-14 on the shipping signature (SPEC-0024 if merged, else ad-hoc noted), agent never answers a TCC prompt, §6 fallback lists SPEC-0024 follow-ups; SPEC-0024 in Related/header. (10) Verdict "Sair do {app}" secondary is provisional; added to AC-19 owner judgement | Independent review findings, all confirmed |
| 2026-12-20 | Cross-spec consistency pass (M4) | AC-14 gated on the project identity existing (`sign-local.sh` passes its keychain probe without a prompt), not on SPEC-0024 having merged; the fallback re-signs a scratchpad copy ad-hoc with `--options runtime` (a plain `bun tauri build` without an identity has no runtime flag, SPEC-0024 §3.1 item 3), cleans it up with `lsregister -u`, records the ad-hoc cdhash in §7 and adds an owner re-check on the project-signed bundle (header, AC-14, §6). §4 preamble: once SPEC-0015 is in, debug bundles stay in notification dry run, so AC-11/AC-12 post no banners | Verified cross-spec review findings (SPEC-0024, SPEC-0015) |
| 2026-12-20 | Implemented; status In progress (owner checks pending) | AC-1…AC-10 pass, AC-11/AC-15/AC-16 in part, AC-12…AC-14 and AC-17…AC-19 to the owner (§7); deviations in §8 (shown set = whole predicted `via_extra`, empty `quitExtra` without a predicted GUI pid, local `sent`/`seen`, status line outside the region, expandable rule includes a quit phase, focus fallback to the row button) |
| 2026-12-20 | Code review fixes | (1) A resolved request from `stillRunning`/`failed` reads `forcing`/`quitting` until a snapshot carries a different phase (`sentFrom`), so the force offer does not come back early; (2) the main-thread GUI job is cancelled on timeout, so a late job makes no AppKit call; (3) a predicted GUI set that AppKit does not find signals only the shown pids. Regression tests for each (§8) | Code review findings, confirmed |
| 2026-12-20 | Changed by SPEC-0015 (merged after this spec) | `isExpandable` is true for every app row (rule 9, §3.1 item 2); the mute toggle closes every expanded region, outside the actions group. `quit-controls.test.tsx` updated: a one-process row without `canQuit` now expands to the toggle only; the region order is `group`, `UL`, toggle. The four region combinations live in `app-row.test.tsx` |
| 2026-12-24 | App rows with no app process to ask list every process that gets `SIGTERM` instead of "O app vai fechar normalmente" (`AppRowDto.quitAsksApp`, `plan::shown`), and their "still running" line does not mention a save window (§3.1 item 3, §3.2, §3.4, §3.9, §6, AC-6, deviations 2 and 3) | Post-release audit: quitting "Xcode" while only its toolchain `git` ran from a terminal ended those processes with a text that said the app would ask about unsaved work (NFR-11) |
| 2026-12-24 | AC-19 loses the question on the verdict "Sair do {app}" button (dropped, not passed) and AC-11 its fallback path through that button; §3.1 item 8 is history | SPEC-0025 §3.2 removed the suggestion (owner decision, 2026-12-21). Post-release audit: checks must match the UI that ships |
| 2026-12-25 | Rows whose predicted app AppKit does not find can be quit: the request answers `noApp`, the tracker remembers the row, and the next confirmation lists every process, with force quit after it as usual (§3.1 items 3 and 7, §3.2, §3.4, §3.5 "Rows with no app", §3.6, §3.9, §6, AC-20…AC-22) | Known gap of 2026-12-24: Homebrew's Python run from a terminal got the app copy, every quit failed, and force quit was never offered (FR-30, FR-31, NFR-11) |
| 2026-12-25 | A graceful request signals only processes that the last snapshot sent to the panel named (`quit_shown`, `Shown`, §3.2, §3.5, §3.6, §6, AC-23); the quit confirmation closes when its row leaves the snapshot; `aria-disabled` instead of `disabled` while sending; multiple clicks ignored (§3.1 items 3 and 7, AC-24) | Independent review of PR 67: the shown set came from Rust's newest process data, so a process that joined an open confirmation's row was signalled without having been listed (own rows and tool rows had this since the first version, NFR-11); after `noApp` the keyboard focus was lost (NFR-5); a fast third click could confirm an unread list |
| 2026-12-25 | Changed by [SPEC-0032](SPEC-0032-windows-linux-processes-and-quit.md) §3.6, §3.9 and §3.10: `quit_app` may carry `seq` and the tracker keeps the last 4 snapshots instead of one; `quitNote`; Windows and Linux have their own `os` and `deny` files | The port (SPEC-0030). macOS sends no `seq`, has no note and acts on the last snapshot, as before |
