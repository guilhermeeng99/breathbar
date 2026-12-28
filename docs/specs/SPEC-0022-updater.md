# SPEC-0022: In-app updater

| Field | Value |
| --- | --- |
| Status | In progress (every pre-publish AC passes, AC-15 included (M6 exits 2 and 3); only AC-16 is open: the real v1.0.0 → v1.0.1 update ran on 2026-12-22 and waits for the owner's confirmation; it does not block O-7; tracked as O-5b) |
| Milestone | M6 |
| Requirements | FR-65, NFR-9 (the update part: same identity and no Gatekeeper step after the first install), NFR-4 (CSP unchanged), NFR-1, NFR-2 (no extra wake-ups worth measuring), NFR-5, NFR-6, NFR-10 |
| Related ADRs | [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md), [ADR-0002](../architecture/decisions/0002-distribution-outside-app-store.md), [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md) |
| Depends on | SPEC-0002 (`panel::show`, `panel:will-show`), SPEC-0009 (footer §3.8, `Button`, Zustand, `useT`), SPEC-0013 (settings file, `SettingsState`, `settings:changed`, Settings window, `capabilities.test.ts`, `height_for`), SPEC-0015/0016/0017 (`settings::apply::update<E>`, canonical field order, hand-written `Default`, TS `PatchKey`, the "Sobre" group), SPEC-0024 (`sign-local.sh`, `check-signature.sh`, the `signing` environment), SPEC-0021 (owns the minisign key, `scripts/create-updater-key.sh`, `plugins.updater.pubkey`, the release build, asset names and `latest.json`; §3.2, §3.9). **Merge order**: after SPEC-0013, 0015, 0016, 0017 and 0024; independent of SPEC-0021's merge (works with no pubkey, §3.3). **Soft order with SPEC-0019** (shared settings field order and fieldset order, §3.6, §3.7): either may merge first; the second pins the full `to_json(default)` golden and retunes `height_for`. **Consumed by** SPEC-0021 (the endpoint and the `latest.json` keys this spec reads, §3.9) and SPEC-0023 (install guide; its O-5/O-6 cite AC-15 for v1.0.0 and O-5b cites AC-16 as the post-release confirmation) |
| Branch / PR | `spec/0022-updater` / #36 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

Breathbar checks GitHub Releases for a newer version once a day, downloads it
in the background, verifies its minisign signature, and shows "Reiniciar para
atualizar" in the panel footer. One click installs the new bundle in place and
relaunches. Everything runs in Rust with `tauri-plugin-updater`; the WebView
gets three narrow commands and no plugin permission. The check is a plain
`GET` of one fixed URL: it is the only network call Breathbar makes
(ADR-0005), and a Settings switch turns automatic checks off. Files the app
writes itself carry no quarantine attribute, so an update opens without the
Gatekeeper step, and the same self-signed identity (SPEC-0024) keeps TCC grants
such as Full Disk Access.

## 2. Scope

**In scope**
- `tauri-plugin-updater` 2.14 wired in Rust: config, availability rules,
  scheduler thread, state machine, staging in memory, install and relaunch.
- Settings field `autoCheckUpdates` (default on) and a Settings group
  "Atualizações" (switch, "Procurar agora", status).
- Panel footer update row ("restart to update").
- `plugins.updater.endpoints` and `requireSignedVersion` in `tauri.conf.json`
  (not the `pubkey`: SPEC-0021 §3.5 writes it in the owner's run).
- `scripts/make-updater-fixtures.sh`, `scripts/updater-e2e.sh` (agent mode and
  the owner's pre-release mode, §3.8).
- Tests: pure schedule and state-machine tests, a Rust test against a local
  mock `latest.json` server, Vitest for the UI, an end-to-end update between
  two signed debug bundles.
- Docs: ADR-0005 and ADR-0011 dated notes, overview, UX spec, owner checklist.

**Out of scope**
- Building, signing and publishing releases and `latest.json` (SPEC-0021).
- The minisign key: `scripts/create-updater-key.sh`, its self-test, the
  `signing` secrets and the `v*` tag policy, and writing `plugins.updater.pubkey`
  (SPEC-0021 §3.5, its AC-4 and AC-10). No `.pub` file is committed.
- Install guide, terminal script, Homebrew (SPEC-0023).
- Release notes in the UI, update channels, delta updates, rollback UI.
- Install-on-quit (§6). Notifications about updates (none: calm by design).
- `tauri-plugin-process` (§3.1-6).

## 3. Design

### 3.1 Facts this design rests on (verified 2026-12-20)

Read in `tauri-plugin-updater` 2.14.1 (latest 2.x; 3.0 is alpha),
`tauri-plugin-process` 2.4.0, tauri 2.13.1 and tauri-cli/tauri-bundler at tags
`tauri-cli-v2.13.1` / `tauri-bundler-v2.11.1` (`gh api`).

1. **Config** (`src/config.rs`): `plugins.updater` = `{ pubkey (required),
   endpoints, requireSignedVersion, allowDowngrades, dangerous* }`. A non-https
   endpoint is an error in release builds and only a warning with
   `debug_assertions` (`validate_endpoints`).
2. **Check** (`Updater::check`, `src/updater.rs:533`): `GET` with
   `Accept: application/json` and `User-Agent: tauri-plugin-updater/2.14.1`;
   nothing else is sent (our URL has no `{{current_version}}`). `204` → `None`;
   a non-success status is logged and ends as `Error::ReleaseNotFound` (status
   not kept); a release whose version is not greater than ours → `None`;
   otherwise the static manifest's `platforms` is searched for
   `darwin-aarch64-<installer>` then `darwin-aarch64` (`get_urls`), missing →
   `TargetsNotFound`. reqwest follows redirects (GitHub's
   `releases/latest/download/…` answers with a redirect to its asset host).
3. **Download** (`Update::download`, `:819`): the whole package into a
   `Vec<u8>`, then `verify` (minisign over the bytes). `Update::timeout` is a
   public field (default `None`).
4. **Signed version** (`verify_signed_version`, `:1926`): with
   `requireSignedVersion: true`, the signature's trusted comment must carry
   `version:<v>` equal to the manifest's version, else `SignedVersionMismatch`
   / `MissingSignedVersion`. tauri-cli 2.13.1 writes it on every build
   (`bundle.rs:312`, `sign_file(…, Some(settings.version_string()))`), and
   `tauri signer sign --app-version` does it by hand. So a tampered manifest
   cannot pair a new version number with an older signed package.
5. **macOS install** (`install_inner`, `:1486`): `install(bytes)` verifies
   again, untars to a temp dir on the app's volume, swaps it with the bundle at
   the running executable's `.app` path (`renamex_np(RENAME_SWAP)`, fallback
   two renames with restore), and only if that fails with `PermissionDenied`
   runs the swap through `osascript … with administrator privileges` on the
   main thread (a password dialog). Failure that loses the old bundle →
   `PreviousAppNotRestored(path)`. It does not relaunch.
6. **Relaunch**: `tauri-plugin-process`'s `restart` command is
   `app.request_restart()` and nothing else. tauri 2.13.1 `AppHandle::request_restart`
   (`src/app.rs:744`) exits with `RESTART_EXIT_CODE` and `process::restart`
   relaunches through `/usr/bin/open -n -g <bundle>` (`src/process.rs:92-119`),
   reading the new bundle. **So no `tauri-plugin-process`**: Rust calls
   `request_restart` itself, and no WebView gets a `process:*` permission.
7. **Updater artifacts are opt-in at build time**: with
   `bundle.createUpdaterArtifacts` true, `--bundles app` also produces
   `Breathbar.app.tar.gz`, and tauri-cli then *requires*
   `TAURI_SIGNING_PRIVATE_KEY` ("A public key has been found, but no private
   key"). Without the flag, `plugins.updater.pubkey` changes no build. With
   the flag, a `pubkey` that does not decode stops the build ("failed to decode
   pubkey", `bundle.rs:271-303`, so an `""` placeholder would break every
   updater build), and a private key that does not match it only logs a
   warning ("does not match the public key", `:314-318`).
9. **The plugin cannot start without a pubkey.** The plugin's `Config`
   deserializer has `pubkey: String` with no default (`src/config.rs:169`), and
   tauri 2.13.1 deserializes `plugins.updater` before the plugin's `setup`
   (`src/plugin.rs:803`, "Error deserializing 'plugins.updater'…"), so a
   missing `plugins.updater` or a missing `pubkey` fails app start if the
   plugin is registered. `Builder::pubkey` only overrides after that
   deserialization (`src/lib.rs:268-279`). `Context::config_mut()` and the
   public `PluginConfig(pub HashMap<String, JsonValue>)` let Rust insert a
   pubkey into the context before the builder runs.
10. **The `.pub` file is already base64.** `tauri signer generate` writes
    `base64(minisign public key box)` to `<key>.pub` (tauri-cli
    `helpers/updater_signature.rs`, `generate_key`/`save_keypair`), and the
    updater does `base64_to_string(pub_key)` then `PublicKey::decode`. So
    `plugins.updater.pubkey` is the `.pub` content as is, never re-encoded.
8. **No quarantine on files Breathbar writes.** Quarantine is added by
   LaunchServices-aware downloaders or apps with `LSFileQuarantineEnabled`;
   our `Info.plist` has neither and the plugin writes with `std::fs`/`tar`.
   Scratch check on macOS 27.0.1: a file written by a freshly compiled C tool
   carries only `com.apple.provenance`, no `com.apple.quarantine`. AC-12 checks
   the real extracted bundle.

### 3.2 Configuration and keys

This spec's PR adds to `tauri.conf.json` (and nothing in `bundle`):

```json
"plugins": { "updater": {
  "endpoints": ["https://github.com/guilhermeeng99/breathbar/releases/latest/download/latest.json"],
  "requireSignedVersion": true
} }
```

and SPEC-0021 §3.5 step 4 later adds, in the owner's run:

```json
  "pubkey": "<contents of the .pub file (already base64 of the minisign public key box)>"
```

- **Key ownership: SPEC-0021 alone.** The minisign pair, `scripts/create-updater-key.sh`
  (owner flow, `--self-test`, `--preflight-only`), the `signing` environment
  secrets `TAURI_SIGNING_PRIVATE_KEY` / `…_PASSWORD`, the `v*` tag deployment
  policy, and writing the `.pub` content to `plugins.updater.pubkey` are
  SPEC-0021 §3.5 (its AC-4, AC-10). The single source of truth for the public
  key is `plugins.updater.pubkey` in `tauri.conf.json`; no `.pub` file is
  committed. Its preflight ("no `plugins.updater.pubkey`") holds for this
  spec's committed config, and its `jq` write adds only that key to the
  `plugins.updater` object added here.
- **No placeholder.** Until the owner's run, `pubkey` is **absent**, never
  `""` (an empty string would stop every updater build, §3.1-7). Both states
  are valid in CI: AC-1 passes with no key, or with a key that decodes. So
  this spec's implementation merges without the owner; the owner step is an
  owner-checklist item (AC-14) that keeps the spec *In progress*, not a red
  test. The hard gate is on the release side: SPEC-0021's `verify` job refuses
  to release unless `plugins.updater.pubkey` is present, non-empty and
  decodes as a minisign public key with the AC-1 decoder (SPEC-0021 §3.6,
  AC-7; §3.9).
- **Running without a key** (§3.3): the app never registers the plugin when it
  has no pubkey (§3.1-9 would fail app start), and reports
  `Unavailable(NoKey)`. The agent develops and tests with throwaway keys
  through the debug overrides of §3.3 and build-time `--config` overrides (§3.8).
- **Updater artifacts** stay off in the committed config
  (`createUpdaterArtifacts` unset, as SPEC-0021 fact 2 requires): contributors'
  `bun tauri build`, CI `App build` (`--no-bundle`) and SPEC-0024's
  `sign-local.sh` keep working without the minisign key (§3.1-7). Releases
  do not use them either (SPEC-0021 §3.13): `package.sh` makes the tar.gz and
  `updater-sign.sh` the `.sig`; `updater-e2e.sh` and the fixtures do the
  same (`updater_tgz` from `scripts/release/lib.sh`, then `tauri signer sign
  --app-version`). No overlay file exists.

### 3.3 Availability (`updater/env.rs`, pure + one probe)

```rust
pub enum Availability { Enabled { endpoint: Url, pubkey: String }, Unavailable(Why) }
#[serde(rename_all = "camelCase")] pub enum Why { NotBundled, Translocated, DevBuild, NoKey }
pub fn decide(exe: &Path, debug: bool, config_pubkey: Option<&str>,
              env_endpoint: Option<&str>, env_pubkey: Option<&str>) -> Availability;
pub fn prepare(ctx: &mut tauri::Context<Wry>) -> Availability; // reads, decides, inserts pubkey
```

Rules, in this order:
- `exe` not inside `*.app/Contents/MacOS/` → `NotBundled` (`bun tauri dev`,
  `cargo run`): nothing to swap.
- Path contains `/AppTranslocation/` → `Translocated` (a quarantined app run
  in place from Downloads lives on a read-only random path; the UI asks to
  move it to Applications).
- Debug build: without `BREATHBAR_UPDATER_ENDPOINT=<url>` → `DevBuild`, so
  agent and CI runs never reach GitHub. With it (http allowed, §3.1-1), the
  pubkey is `BREATHBAR_UPDATER_PUBKEY` (the `.pub` content), else the config
  one. Release builds ignore both variables (`cfg!(debug_assertions)` guards
  the reads).
- Release build in a normal bundle → the config endpoint and pubkey.
- No pubkey from either source, or an empty one → `NoKey` (every build made
  before SPEC-0021's owner run; SPEC-0021's `verify` keeps such a build from
  being released).
- `prepare` runs on the `generate_context!()` value before `Builder::build(ctx)` in `lib.rs`: on `Enabled` it writes the
  chosen pubkey into `ctx.config_mut().plugins.0["updater"]["pubkey"]` (and the
  endpoint into `endpoints`) and the caller registers
  `tauri_plugin_updater::Builder::new().build()`; on `Unavailable` the plugin is
  **not registered** (§3.1-9), so app start never depends on a key.
- `Unavailable` registers no thread and no timer (AC-9); the commands of §3.5
  still answer (`get_update_status` → `unavailable`, the others → error
  `"notReady"`).

### 3.4 Scheduler and state machine (`updater/schedule.rs`, `updater/machine.rs`)

One `std::thread` named `updater` (QoS utility) owns the state machine and
blocks on `mpsc::Receiver<Msg>::recv_timeout(wait)`; async plugin calls run
with `tauri::async_runtime::block_on`. No tokio dependency, no polling loop.

```rust
enum Msg { Tick, PanelWillShow, CheckNow, PrefsChanged, Apply }
pub const STARTUP_DELAY: Duration = 60 s;    pub const PERIOD: Duration = 24 h;
pub const RETRY_AFTER_FAILURE: Duration = 4 h; pub const PANEL_MIN_GAP: Duration = 15 min;
pub const MAX_WAIT: Duration = 1 h;           // wall clock is re-read at least hourly
pub fn due_in(now: SystemTime, last: Option<Attempt>, auto: bool) -> Option<Duration>;
pub fn panel_should_check(now: SystemTime, last: Option<Attempt>, auto: bool) -> bool;
```

- `Attempt { at: SystemTime, ok: bool }`, in memory only. Wall clock, so a
  night of sleep counts (monotonic timers stop during sleep); `wait =
  min(due_in, MAX_WAIT)`. A clock that went backwards (`now < at`) counts as
  due.
- `due_in`: `auto == false` → `None`; no attempt → `STARTUP_DELAY` from thread
  start; else `at + (ok ? PERIOD : RETRY_AFTER_FAILURE) - now`, floored at 0.
- `panel_should_check`: `auto`, and (no successful attempt in the last
  `PERIOD`), and (no attempt at all in the last `PANEL_MIN_GAP`). Offline
  users opening the panel often cause at most 4 checks an hour.
- `panel::show` (SPEC-0002) sends `PanelWillShow` on the unbounded channel
  (never blocks the main thread); `set_settings` sends `PrefsChanged`
  after a change of `autoCheckUpdates`; turning it on runs the panel rule.

States (published to a `Mutex<UpdateStatus>` and emitted, §3.5):

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Checking: due / PanelWillShow rule / CheckNow
    Checking --> Idle: none (upToDate) / error (failed)
    Checking --> Downloading: newer version
    Downloading --> Ready: bytes verified
    Downloading --> Idle: error (failed)
    Ready --> Installing: Apply
    Installing --> [*]: source.restart() = request_restart()
    Installing --> Ready: install error (installError = true)
```

- Single flight by construction (one thread). `CheckNow` works with `auto`
  off (the user asked); `Tick`/`PanelWillShow` need `auto`. In `Ready`,
  checks are skipped until restart.
- **Staging in memory**: `Ready` holds the plugin's `Update` and the verified
  `Vec<u8>` (the `.app.tar.gz`, a few MB). The bundle on disk never changes
  before the user clicks, and the admin dialog (§3.1-5) can only follow a
  click. Quitting drops the package; the next launch downloads it again.
- **Install** on `Apply` (only in `Ready`): status `Installing`, emit,
  `panel::hide`, `source.install(&staged)` (the plugin's `update.install(&bytes)`,
  which verifies again). `Ok` → `info!("update: installed {v}, restarting")`,
  `source.restart()` (the plugin-backed impl calls `app.request_restart()`).
  `Err` → `error!` with the error kind; `PreviousAppNotRestored(p)` logs `p`;
  back to `Ready { installError: true }`.
- Timeouts: `UpdaterBuilder::timeout(30 s)` for the check, `update.timeout =
  Some(300 s)` for the download.
- **Testability**: `machine.rs` is generic over
  `trait Source { fn check(&self) -> Result<Option<Found>, SrcErr>; fn download(&self, f: &Found) -> Result<Staged, SrcErr>; fn install(&self, s: &Staged) -> Result<(), SrcErr>; fn restart(&self); }`
  (`restart` is in the trait so a fake can count it, AC-6) and takes `now` and `auto` as inputs; `source.rs` is the plugin-backed
  impl. `SrcErr` = `Network | NotFound | Signature | Target | Install | Other`
  (mapped from the plugin's `Error`; only the kind is logged, no URLs with
  user data exist).
- **Exit rule**: if a later change adds a `RunEvent::ExitRequested` handler,
  it must not call `prevent_exit` when `code == Some(RESTART_EXIT_CODE)`,
  or the update never relaunches. Guard (AC-6): `updater/exit_rule_tests.rs`
  reads every `.rs` file under `src-tauri/src` (`env!("CARGO_MANIFEST_DIR")`)
  and fails if one contains `prevent_exit` but not `RESTART_EXIT_CODE`. Today
  `lib.rs`'s run callback handles only `RunEvent::Reopen`, so the test passes;
  a future handler must be a named function with its own unit test
  (`code == Some(RESTART_EXIT_CODE)` → no `prevent_exit`).
- Debug-only `BREATHBAR_UPDATER_APPLY_WHEN_READY=1` sends `Apply` on entering
  `Ready` (end-to-end test, §3.8); compiled out of release builds.
- Debug-only `BREATHBAR_UPDATER_NO_ESCALATION=1` (set by `updater-e2e.sh`):
  before `install`, the plugin-backed `Source` creates and removes a temp file
  next to the bundle; if that fails, it returns `SrcErr::Install` **without**
  calling the plugin, so the `osascript … with administrator privileges` path
  (§3.1-5) can never open a password dialog during an agent run. Compiled out
  of release builds, where that dialog after a click is the intended path.

### 3.5 IPC, events and permissions

```rust
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateStatus {
    Unavailable { why: Why }, Idle { last: Option<LastResult> },   // "upToDate" | "failed"
    Checking, Downloading { version: String },
    Ready { version: String, install_error: bool }, Installing { version: String },
}
```

| Command | Args | Returns | Granted to |
| --- | --- | --- | --- |
| `get_update_status` | — | `Stamped` (`UpdateStatus` + `seq`) | `main`, `settings` |
| `check_for_updates` | — | `()` (sends `CheckNow`) | `settings` |
| `apply_update` | — | `()` or error `"notReady"` (sends `Apply`) | `main`, `settings` |

All `#[tauri::command(async)]`, added to `build.rs`'s `AppManifest`. Event
`update:changed` (`Stamped`) to every WebView on each transition. `Stamped`
is `UpdateStatus` flattened with a `seq: u64` that `publish` bumps on every
transition (`{"seq":3,"state":"ready",…}`); the store drops a payload whose
`seq` is at or below the one it holds, so a command reply that lost the race
with a newer event cannot overwrite it.
**No `updater:*` or `process:*` permission in any capability file**: the
plugin's own JS commands exist but no window may call them (AC-8). CSP is
unchanged: the request is made by Rust, so no remote origin appears in
`connect-src` (overview's "except the updater endpoint" wording is corrected).

### 3.6 Settings (changes to SPEC-0013/0015/0016)

- `Settings` gains `#[serde(default = "default_auto_check_updates")] pub auto_check_updates: bool`
  (default `true`), **last**, after SPEC-0019's `scanDownloads` and
  `scanNodeModules` in the canonical order (`… onboarded, scanDownloads,
  scanNodeModules, autoCheckUpdates`; SPEC-0019 §3.7); the
  hand-written `Default` lists it; `SettingsPatch` gains
  `auto_check_updates: Option<bool>`; TS `PatchKey` gains `"autoCheckUpdates"`;
  `DEFAULT_SETTINGS` and `isSettingsView` extended.
- **Soft merge order with SPEC-0019.** Either may merge first; each places its
  own fields and fieldset at the shared positions. The spec that merges
  **second** pins the full golden in SPEC-0013 AC-1 and retunes `height_for`.
  If this spec merges last the golden is
  `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":false,"scanDownloads":false,"scanNodeModules":false,"autoCheckUpdates":true}`;
  if it merges first, the same string without the two `scan*` fields.
- Default on because FR-65 asks for automatic updates and the check sends
  nothing about the user (§3.10); the switch is the opt-out.

### 3.7 UI

**Panel footer** (amends SPEC-0009 §3.8 with one slot owned here,
`src/app/footer-update.tsx`, < 90 lines), a row above the links, rendered only
in `ready` / `installing`:

```text
Versão 1.0.1 pronta.                 [Reiniciar para atualizar]
(installError: "Não consegui instalar a atualização…" in role="alert")
```

- `Button` → `apply_update`; in `installing` it is `disabled`,
  `aria-busy="true"`, text `update.installing`. No live region (no
  announcement while the panel updates); the row is in Tab order before the
  links.
- `src/stores/update-store.ts` holds the status and its `seq`: bootstrap
  `get_update_status` once both listeners are registered, `update:changed`
  listener, and a re-read on `panel:will-show` (the hidden panel may miss
  events, as SPEC-0013 §3.9); older or equal `seq` values are dropped.
  `src/lib/update.ts` has the types, `isUpdateStatus`/`parseStamped` guards
  and the invoke wrappers.

**Settings window** (`src/settings-window/updates-group.tsx`, < 140 lines), a
`<fieldset>` "Atualizações" right before "Sobre": after SPEC-0019's
"Armazenamento" (order "Início de sessão" → "Armazenamento" → "Atualizações"
→ "Sobre"), or after "Início de sessão" while "Armazenamento" is absent:
checkbox `update.auto.label` (saves `{ autoCheckUpdates }` through
SPEC-0013's queue), hint `update.auto.hint`, `Button` `update.checkNow`
(disabled in `checking`/`downloading`/`installing`/`unavailable`), a
`role="status"` line with the status text, and in `ready` the same restart
button as the footer. In `unavailable` the status line maps every `Why`
explicitly: `translocated` → `update.unavailable.translocated`; `notBundled`,
`devBuild` and `noKey` → `update.unavailable.dev` (all three are builds no user
gets from a release; a `switch` over `Why` with no `default` keeps a new
variant from rendering nothing, AC-10). `height_for` is retuned under the
soft-merge rule of §3.6 (SPEC-0013 AC-15 re-run).

### 3.8 Tests with a local mock `latest.json`

- **Fixtures** (`scripts/make-updater-fixtures.sh`, run once by the agent;
  output committed in `src-tauri/tests/fixtures/updater/`): a throwaway key
  made in `mktemp -d` and deleted at the end; committed are only `test.pub`
  (as written by `tauri signer generate`, already base64, §3.1-10),
  `payload.tar.gz` (a dummy `Breathbar.app/Contents/Info.plist`, archived by
  `updater_tgz` in `scripts/release/lib.sh`, the `tar` recipe SPEC-0021's
  `package.sh` uses; the mock server serves it as
  `Breathbar_1.2.3_aarch64.app.tar.gz`),
  `payload-1.2.3.sig` (`--app-version 1.2.3`), `payload-unversioned.sig`
  (signed without `--app-version`), `payload-otherkey.sig`. No private key is
  committed (SPEC-0024's `check-no-private-keys.sh` stays green).
- **Rust mock-server test** (`updater/mock_server_tests.rs`, `#[cfg(test)]`):
  a `std::net::TcpListener` on `127.0.0.1:0` in a thread serves canned
  responses; `tauri::test::mock_builder()` with the updater plugin, config set
  through `Context::config_mut()` (`pubkey` = the contents of `test.pub`, as
  is), and `updater_builder().endpoints([http://127.0.0.1:<port>/latest.json])`.
  Cases in AC-4. No external network; runs in CI's Rust job. New
  dev-dependency `tauri` with feature `test` (mock runtime; same version).
- **End to end, agent mode** (`scripts/updater-e2e.sh`, < 250 lines, local):
  1. Throwaway key in `mktemp -d` (`tauri signer generate --ci -p ""`); `$PUB`
     = its `.pub` content. No `createUpdaterArtifacts` (as in a release,
     SPEC-0021 §3.13).
  2. Old bundle: `sign-local.sh --debug -- --config '{"version":"0.0.0","plugins":{"updater":{"pubkey":"'$PUB'"}}}'`
     (version set explicitly; extra tauri args only after `--`, SPEC-0024
     §3.5); copy the `.app` aside.
  3. New bundle: the same build with `"version":"0.0.1"`, then the archive
     as SPEC-0021 makes it: `updater_tgz` (`scripts/release/lib.sh`, shared
     with `package.sh`) and `tauri signer sign -f <throwaway key> -p ""
     --app-version 0.0.1` (as `updater-sign.sh`). Fails unless the `.sig`'s
     key number equals `$PUB`'s and its trusted comment ends in
     `version:0.0.1`.
  4. Assets named as SPEC-0021 §3.7 names them: `Breathbar_0.0.1_aarch64.app.tar.gz`
     (+ `.sig`) and a `latest.json` with both `darwin-aarch64-app` and
     `darwin-aarch64` pointing at `http://127.0.0.1:<port>/Breathbar_0.0.1_aarch64.app.tar.gz`;
     served by `scripts/lib/serve-static.ts` (`Bun.serve`, loopback only).
  5. Install dir: a user-owned `mktemp -d` (never `/Applications` in agent
     mode), so `PermissionDenied` and the admin `osascript` path cannot
     happen; `BREATHBAR_UPDATER_NO_ESCALATION=1` makes sure of it (§3.4).
  6. AC-13 run: launch the old app with `open -n --env BREATHBAR_UPDATER_ENDPOINT=… --env
     BREATHBAR_UPDATER_PUBKEY=$PUB --env BREATHBAR_UPDATER_NO_ESCALATION=1`
     (debug-only hooks; the pubkey is also baked in by step 2) and no
     auto-apply; RSS at 55 s (`Idle`) and 2 s after `update: ready 0.0.1`
     (`Ready`), then quit it. AC-12 run: launch it again with
     `BREATHBAR_UPDATER_APPLY_WHEN_READY=1` added, wait for "Breathbar 0.0.1
     started" in the log, then for a `sampler: sample` line after that line
     within 30 s, then check AC-12. Log checks and the wait loop live in
     `scripts/lib/updater-e2e-checks.sh` (Vitest:
     `src/test/updater-e2e-checks.test.ts`).
  7. **Watchdog**: if no process logs version 0.0.1 within 90 s, the script
     kills the app and the server and exits non-zero with `update did not
     complete: possible App Management/TCC prompt, owner check AC-15`. The
     agent never clicks or answers a system prompt (App Management,
     password, TCC) and never changes System Settings or TCC; if one appears it
     records it in §7 and the observation moves to the owner's AC-15.
  8. Cleans up the key, server and processes on exit (`trap`).
- **Owner pre-release mode** (`updater-e2e.sh --owner`). It runs the app on
  the owner's real data and needs Full Disk Access granted by hand, so the
  owner runs it; an agent may start and drive it only when the owner is
  present and asks for it. Either way the owner does every TCC/System Settings
  click and authentication and gives the Gatekeeper y/n answer (relayed
  through the agent when it drives). Same builds as steps 1–4, then:
  1. Refuses to start if `/Applications/Breathbar.app` exists (asks the owner
     to move their copy away; never overwrites it).
  2. **Amended 2026-12-20 (SPEC-0023 §3.11, terminal installer primary):**
     the script installs the old bundle itself with `ditto` into
     `/Applications` (no quarantine: the end state of `scripts/install.sh`,
     the install path both READMEs lead with), fails if
     `com.apple.quarantine` is present or `check-signature.sh` fails, records
     the DR, and opens it once normally, so 0.0.0 runs from `/Applications`
     with the owner's real data. (Was: a DMG downloaded in Safari, `xattr`
     on the DMG and the app, Open Anyway; on macOS 27 an un-notarized browser
     download is moved to the Trash with no Open Anyway, so that is no longer
     the first-install state.)
  3. The owner grants Full Disk Access (System Settings › Privacy & Security
     › Full Disk Access, Breathbar on; the owner authenticates), checks that
     the storage section shows no hidden places (SPEC-0019's probe), and
     quits it. The script waits for the process to end, records the size of
     the app log (`~/Library/Logs/<bundle id>/Breathbar.log`) with its inode
     (`log_mark`; the log rotates at 5 MB by renaming, so the check reads the
     rest of the renamed file plus the new one, `log_since`) and relaunches
     it with `open -n --env BREATHBAR_UPDATER_ENDPOINT=… --env
     BREATHBAR_UPDATER_PUBKEY=…` (no auto-apply, no `NO_ESCALATION`); the
     owner clicks "Reiniciar para atualizar" in the panel, then quits 0.0.1
     and reopens it from Finder.
  4. Prints one `PASS:`/`FAIL:` line each (exit 1 on any `FAIL`): installed
     version 0.0.1; no `com.apple.quarantine`; `check-signature.sh`; DR
     unchanged; **FDA kept**, read from the app's own log, only past the
     recorded offset: the first `privacy: fda=<State>` after "Breathbar 0.0.1
     started" must be `Granted` (`log_fda_after_update` in
     `scripts/lib/updater-e2e-checks.sh`); no Gatekeeper prompt (the owner
     answers y/n). The owner records any App Management or password prompt
     during the swap in §7.
  5. Prompts: each waits for a line on stdin, or, with
     `BREATHBAR_E2E_AUTOCONTINUE_FILE=<path>`, for that file to exist (1 s
     polls, 15 min limit; its first line is the reply; it is deleted), so an
     agent the owner asked to drive the run (see above) can pass on the
     owner's answers from another process; it never answers on its own. The
     reply must be written atomically (write `<path>.tmp`, then `mv` it to
     `<path>`): the file counts as soon as it exists. The script removes a
     stale `<path>` before it installs, so a leftover from an aborted run
     cannot skip the first prompt (`owner_reply`; Vitest cases in
     `src/test/updater-e2e-checks.test.ts`).
  6. Cleanup is printed, not done: move `/Applications/Breathbar.app` to the
     Trash and remove its Full Disk Access entry in System Settings (the owner
     does both; same bundle id and DR as a real install).
  Limit: these are debug-profile bundles (the endpoint hooks are
  `debug_assertions` only). Gatekeeper, quarantine, App Management and TCC
  depend on the signature, the bundle id and the xattrs, which are the same as
  in a release bundle, so the result stands for v1.0.0; AC-16 confirms it with
  real releases later.

### 3.9 Contract with SPEC-0021 (release workflow)

SPEC-0021 owns the release side; this spec only reads it. Cited, not restated:
- Build (SPEC-0021 §3.13, which replaces §3.6 steps 2–4): `bun tauri build
  --no-bundle`, then `scripts/release/bundle.sh` makes the **unsigned** `.app`
  (`bun tauri bundle --bundles app`, no secret, no `--config` overlay,
  `createUpdaterArtifacts` never set). After `codesign`,
  `scripts/release/package.sh` makes `Breathbar_V_aarch64.app.tar.gz` with
  `tar` (one top-level `Breathbar.app/`, no AppleDouble files or xattrs, as
  §3.1-5 needs). The `.sig` comes from `scripts/release/updater-sign.sh` in a
  separate `updater-sign` job (`tauri signer sign --app-version V`, the two
  minisign secrets in that step only), which fails unless the signature's key
  number equals the committed pubkey's.
- Assets (SPEC-0021 §3.7): `Breathbar_V_aarch64.app.tar.gz` + `.sig`, and
  `latest.json` with `version`, `notes`, `pub_date` and `platforms` keys
  `darwin-aarch64-app` and `darwin-aarch64`, both pointing at
  `https://github.com/<owner>/<repo>/releases/download/vV/Breathbar_V_aarch64.app.tar.gz`.
  The plugin tries `darwin-aarch64-app` first, then `darwin-aarch64` (§3.1-2);
  either entry is enough, and AC-4's mock serves the same shape.
- Endpoint: this spec's `releases/latest/download/latest.json` resolves only
  for a published, non-prerelease release (SPEC-0021 §3.8: drafts until the
  owner publishes; nothing public before v1.0.0).
- Gate: SPEC-0021's `verify` job refuses a release unless
  `plugins.updater.pubkey` is present, non-empty and decodes as a minisign
  public key (same decoder as AC-1; SPEC-0021 §3.6, AC-7), and its `assemble.sh` checks the `.sig` key number
  against that pubkey and the `version:V` trusted comment (needed by
  `requireSignedVersion`, §3.1-4).
- Publishing a release, pushing a release tag, creating the key and uploading
  secrets are owner actions (SPEC-0021 §3.2).

### 3.10 Privacy and network (ADR-0005)

The only request: `GET` of the fixed URL above, then the asset URL it names,
both on github.com, redirected to GitHub's asset host; headers `Accept` and the
plugin's fixed `User-Agent`; no cookies, no identifiers, no version in the URL.
GitHub sees the IP address, as with any download. ADR-0005 gets a dated note
naming the hosts and stating that the WebView CSP has no remote origin. The
onboarding sentence (SPEC-0016) stays true; `update.auto.hint` says what is
asked and when.

### 3.11 Strings (both catalogs)

| Key | pt-BR | en |
| --- | --- | --- |
| `update.ready` | Versão {version} pronta. | Version {version} is ready. |
| `update.restart` | Reiniciar para atualizar | Restart to update |
| `update.installing` | Atualizando… | Updating… |
| `update.error.install` | Não consegui instalar a atualização. O Breathbar continua na versão atual. | Couldn't install the update. Breathbar stays on the current version. |
| `update.legend` | Atualizações | Updates |
| `update.auto.label` | Procurar e baixar atualizações automaticamente | Check for and download updates automatically |
| `update.auto.hint` | Uma vez por dia, o Breathbar pergunta ao GitHub se há uma versão nova. Nada sobre você ou o seu Mac é enviado. | Once a day, Breathbar asks GitHub whether there is a new version. Nothing about you or your Mac is sent. |
| `update.checkNow` | Procurar agora | Check now |
| `update.status.checking` | Procurando… | Checking… |
| `update.status.upToDate` | Você está na versão mais recente. | You're on the latest version. |
| `update.status.downloading` | Baixando a versão {version}… | Downloading version {version}… |
| `update.status.failed` | Não consegui verificar agora. Vou tentar de novo mais tarde. | Couldn't check right now. I'll try again later. |
| `update.status.failedManual` (automatic check off) | Não consegui verificar agora. | Couldn't check right now. |
| `update.unavailable.translocated` | Mova o Breathbar para a pasta Aplicativos para receber atualizações. | Move Breathbar to the Applications folder to get updates. |
| `update.unavailable.dev` | Atualizações desligadas nesta versão de desenvolvimento. | Updates are off in this development build. |

`update.unavailable.dev` serves `notBundled`, `devBuild` and `noKey` (§3.7).

### 3.12 Files and logging

| File | Lines |
| --- | --- |
| `src-tauri/src/updater/{mod,env,schedule,machine,source,status}.rs` | < 200 each (mod: thread + commands) |
| `src-tauri/src/updater/{schedule,machine,env}_tests.rs`, `mock_server_tests.rs`, `exit_rule_tests.rs`, `config_tests.rs` | < 300 each |
| `src/lib/update.ts`, `src/stores/update-store.ts`, `src/app/footer-update.tsx`, `src/settings-window/updates-group.tsx` + tests | < 140 each |
| `scripts/make-updater-fixtures.sh`, `scripts/lib/serve-static.ts`, `scripts/lib/updater-e2e-checks.sh` | < 200 each |
| `scripts/updater-e2e.sh` (agent + `--owner` modes) | < 250 |

Dependency: `tauri-plugin-updater = "2.14"` (default features: `rustls-tls`,
`system-proxy`, `zip`, which pulls `tar`/`flate2` the macOS install needs) —
FR-65. Logging: `info!` `update: checking`, `none`, `found {v}`, `ready {v}`,
`installed {v}, restarting`; `warn!` check failures by kind; `error!`
signature and install failures.

## 4. Acceptance criteria

- [x] AC-1 (`updater/config_tests.rs`): `tauri.conf.json` has exactly the
      endpoint of §3.2, `requireSignedVersion: true`, and no
      `createUpdaterArtifacts`; `plugins.updater.pubkey` is in one of two valid
      states: **absent** (before SPEC-0021's owner run), or a non-empty string
      that base64-decodes to a minisign public key box (an `untrusted
      comment:` line, then a line that base64-decodes to `Ed` + 8-byte key
      number + 32-byte key) and is used as is (no second encoding, §3.1-10).
      `""` and any non-decoding value fail. When the agent commits the owner's
      pubkey (SPEC-0021 §3.2 table), it also pins its key number in the test's
      `EXPECTED_KEYNUM`, so the key cannot change unnoticed. A fixture case
      checks `test.pub`'s content passes the same decoder.
- [x] AC-2: `schedule` tests: startup delay, 24 h after success, 4 h after
      failure, `auto` off → `None`, clock going back → due, `MAX_WAIT` cap,
      panel rule (stale + 15 min gap) on boundaries.
- [x] AC-3: `machine` tests with a fake `Source`: none → `Idle(upToDate)`;
      found → `Downloading` → `Ready`; check/download errors → `Idle(failed)`;
      `Tick`/`PanelWillShow` ignored with `auto` off, `CheckNow` honoured;
      checks skipped in `Ready`; `Apply` outside `Ready` → `notReady`; install
      error → `Ready { installError: true }`; every transition emits once.
- [x] AC-4: Mock-server test: newer version with a valid versioned signature →
      `Some`, download verifies; equal/older version → `None`; `204` → `None`;
      `404` → `NotFound`; tampered payload, other-key signature,
      `SignedVersionMismatch` (manifest 9.9.9, signed 1.2.3) and unversioned
      signature → `Signature`; no `darwin-aarch64` entry → `Target`; the
      manifest uses SPEC-0021's shape (both platform keys, §3.9).
- [x] AC-5: `env::decide` table test: dev path, translocated path, debug with
      and without the endpoint variable, release ignores the variables, no or
      empty pubkey → `NoKey` (release; debug with endpoint and no
      `BREATHBAR_UPDATER_PUBKEY`). `prepare` test: `Enabled` writes the pubkey
      into the context config; `Unavailable` leaves the config alone and the
      plugin is not registered; an app built from a context with no pubkey
      starts (mock runtime).
- [x] AC-6: machine test with a fake `Source`: `restart` is called exactly once
      after `install` returns `Ok`, the published state is `Installing` when it
      is called, and it is never called after `install` returns `Err`.
      `exit_rule_tests.rs` (§3.4) passes on the tree and fails on a doctored
      copy with a bare `prevent_exit`.
- [x] AC-7: Settings: `autoCheckUpdates` is the last field (after
      `scanDownloads` and `scanNodeModules` when SPEC-0019 is in), the golden
      of §3.6 for the merge order that happened is pinned, default `true` for
      a missing file and an old file, patch accepted; the "Atualizações"
      fieldset renders right before "Sobre" (after "Armazenamento" when
      present); TS types and guard tests.
- [x] AC-8: `capabilities.test.ts`: exact command sets of §3.5; no `updater:`
      or `process:` permission anywhere; CSP test unchanged (no remote origin).
- [x] AC-9: A debug bundle without `BREATHBAR_UPDATER_ENDPOINT` shows
      `unavailable/devBuild`, starts no `updater` thread and opens no socket
      (`lsof -i -a -p <pid>` empty after 2 min).
- [x] AC-10: Vitest: footer row hidden in `idle`/`checking`/`downloading`,
      shown in `ready`, disabled + `aria-busy` in `installing`, error line on
      `installError`; store re-reads on `panel:will-show`; Settings group
      states, switch saves only `autoCheckUpdates`, "Procurar agora" disabled
      while busy; for every `Why` variant (`notBundled`, `translocated`,
      `devBuild`, `noKey`) the status line renders a defined, non-empty string
      in both locales; both catalogs have every key.
- [x] AC-11: `make-updater-fixtures.sh` leaves no private key anywhere
      (`check-no-private-keys.sh` green, temp dir gone), and a second run
      produces fixtures that pass AC-4 too (the key script itself is SPEC-0021
      AC-4).
- [x] AC-12: `updater-e2e.sh` (agent mode, user-owned `mktemp -d` install dir,
      `NO_ESCALATION` on): the build logs have no "does not match the public
      key"; the old 0.0.0 bundle replaces itself with 0.0.1 and the relaunched
      process logs version 0.0.1 and a sampler tick within 30 s (watchdog 90 s,
      §3.8); `xattr -r` on the installed bundle shows no `com.apple.quarantine`;
      `check-signature.sh` passes with the same DR as before the update. No
      system prompt is answered and no setting is changed; a prompt or a
      watchdog stop is recorded in §7 and handed to AC-15 instead.
- [x] AC-13: Resident memory in `Ready` grows by no more than the package size
      + 5 MB over `Idle` (measured by `updater-e2e.sh` in a run without
      auto-apply, before AC-12's); files < 400 lines; docs of
      §5 updated.
After the owner steps (owner checklist; the spec stays *In progress* until
done; none of them blocks merging the implementation):
- [x] AC-14 (owner): SPEC-0021's owner step is done, i.e. SPEC-0021 AC-10: the
      key exists and is backed up (password manager), `plugins.updater.pubkey`
      is committed (AC-1 then pins its key number), the two minisign secrets
      are in the `signing` environment, and its deployment policies list
      `main` and the `v*` tag.
- [x] AC-15 (owner, pre-release, **satisfies M6 exit criteria 2 and 3 for
      v1.0.0**; run **before** v1.0.0 is published, per the release sequence
      of SPEC-0023 §3.9): `updater-e2e.sh --owner` (§3.8): an old bundle
      installed in `/Applications` by the script as the terminal installer
      does (`ditto`, no quarantine; SPEC-0023 §3.11; was: a DMG downloaded in
      Safari, then `xattr`, before that Open Anyway), opened once and granted
      Full Disk Access, updates to 0.0.1 from the local server; the script
      prints `PASS` for: 0.0.1 installed, no quarantine, `check-signature.sh`,
      same DR, FDA kept (`privacy: fda=Granted` logged by 0.0.1 after the
      relaunch), no Gatekeeper prompt (owner's answer, also reopened from
      Finder); any App Management or password prompt during the swap is
      recorded. This is the check that answers the App Management risk (§6).
- [ ] AC-16 (owner, **after publishing**, after v1.0.1 is public; does not block O-7): confirmation with real releases:
      a v1.0.0 install (terminal installer or manual path, SPEC-0023 §3.11)
      updates through the real endpoint and v1.0.1 opens
      with no Gatekeeper prompt and keeps FDA. Not needed for v1.0.0 (SPEC-0023
      O-5b tracks it as the post-release confirmation). **2026-12-22:** the
      update ran on the owner's Mac through the real endpoint (§7). Still open:
      the owner's word that no prompt appeared.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1–AC-7 | `cargo test` (`updater::*`, `settings::*`) | yes (CI) |
| AC-7, AC-8, AC-10 | Vitest (`update-store`, `footer-update`, `updates-group`, `settings`, `capabilities`, `locales`) | yes (CI) |
| AC-9, AC-11–AC-13 | agent: debug bundle + `lsof`; scripts; `updater-e2e.sh` (agent mode); `ps -o rss` | no |
| AC-14–AC-16 | owner checklist (AC-15: `updater-e2e.sh --owner`) | no |

**Docs to update** (implementation PR): overview (Plugins row: `-updater`
yes, `-process` no; IPC table; events; Security line), ADR-0005 and ADR-0011
dated notes (hosts; quarantine and signed-version facts), UX §3.5 footer and §4
Settings, SPEC-0009 §3.8 note (update slot), SPEC-0013 golden, owner
checklist (AC-14–AC-16, with AC-15 marked as the M6 exit 2/3 check), roadmap
M6, specs README, devlog, CHANGELOG.

## 6. Risks and open questions

- **App Management (macOS 13+)** may ask the user to allow Breathbar to
  modify an app, since a self-signed bundle has no Team ID. Answered only by
  AC-15 (owner, bundle in `/Applications` as the terminal installer leaves it); the
  agent's AC-12 runs in a temp dir and cannot settle it. If it appears, the
  install guide (SPEC-0023) documents it and the install error text stays
  honest. No workaround that weakens a protection; the agent never answers the
  prompt or changes the setting. Answered 2026-12-20 by AC-15
  (`/Applications`, macOS 27.0.1): no App Management or password prompt
  during the swap; nothing to document in SPEC-0023 for v1.0.0. AC-16
  re-checks it on the real release.
- **Debug bundles in AC-15**: the pre-release check uses debug-profile bundles
  because the endpoint hooks are `debug_assertions` only (§3.8 limit). If the
  owner wants release-profile fidelity, a later change may add a test-only
  cargo feature for the hooks that SPEC-0021's release job never enables;
  not needed for the M6 exit as reasoned in §3.8.
- **Hand-offs to sibling drafts** (done in the cross-spec pass of
  2026-12-20): SPEC-0023 O-5/O-6 cite AC-15 as the v1.0.0 check (before
  publishing) and O-5b cites AC-16 as the post-release one; SPEC-0021's `verify` checks
  that the pubkey is present, non-empty and decodes (§3.9); SPEC-0019 and this
  spec share the settings order under a soft merge rule (§3.6). SPEC-0021
  fact 2 ("`plugins.updater` in the config") is met by the `endpoints` this
  spec commits.
- **No install-on-quit**: an update downloaded but not applied is lost at quit
  and fetched again later (a few MB a day at most). Chosen so the bundle never
  changes and no admin dialog appears without a click.
- **Plugin errors lose the HTTP status** (§3.1-2): a GitHub outage and "no
  release yet" both read as `NotFound` → `failed`, retried in 4 h. Before
  v1.0.0 nobody runs a release build, so this is invisible.
- **Owner decision (non-blocking)**: should onboarding mention the daily
  update check? The current sentence stays true (§3.10).
- Losing the minisign private key strands every user on their version until
  they reinstall by hand: backup is part of AC-14.

## 7. Verification

Run on 2026-12-20 from the worktree root (macOS 27, Apple silicon).

| Check | Result |
| --- | --- |
| `bun install --frozen-lockfile`, `typecheck`, `test`, `build` | pass; Vitest 52 files / 784 tests |
| `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` | clean |
| `cargo test --locked` | 523 passed, 16 ignored (31 `updater::*` + `settings::tests_updater`) |
| `bun tauri build --debug` | builds with no pubkey and no `createUpdaterArtifacts` (§3.1-7: the committed config changes no build); again on 2026-12-20 with the owner's pubkey committed: builds, no updater artifacts, no signing key needed |

| AC | Result | How |
| --- | --- | --- |
| AC-1 | pass | `updater::config_tests`: exact endpoint, `requireSignedVersion`, no `createUpdaterArtifacts`, no other key; at implementation the pubkey was absent (valid state) with `EXPECTED_KEYNUM = None`; since 2026-12-20 the owner's pubkey is committed and `EXPECTED_KEYNUM` pins key number `99FFF3C4B8AFBF6C` (bytes `6c bf af b8 c4 f3 ff 99` as in the key box; minisign prints them reversed), `pubkey_is_absent_or_decodes` passes; the decoder accepts `test.pub` and rejects `""`, a double encoding, the raw box and junk; plus a CSP test (AC-8) |
| AC-2 | pass | `updater::schedule::tests` (7): startup delay from thread start, 24 h / 4 h, `auto` off, clock back, `MAX_WAIT`, panel rule on its boundaries, at most 4 offline panel checks an hour |
| AC-3 | pass | `updater::machine::tests` (9) with a fake `Source`; every transition published once |
| AC-4 | pass | `updater::source::mock_server_tests`: `TcpListener` on 127.0.0.1:0, mock runtime with the plugin and `test.pub` as is; newer → `Some` + download equals the payload; equal, older, `204` → `None`; `404` → `NotFound`; tampered payload, other key, 9.9.9 vs signed 1.2.3, unversioned → `Signature`; only `linux-x86_64` → `Target`; manifests with both SPEC-0021 platform keys |
| AC-5 | pass | `updater::env::tests`: 15-row `decide` table; `prepare_with` writes pubkey + endpoint; `Unavailable` leaves the config alone and the mock app builds without the plugin; registering the plugin with no pubkey fails (§3.1-9 documented by a test) |
| AC-6 | pass | `install_ok_restarts_exactly_once_while_installing` (state `Installing` recorded inside `restart`), `install_error_goes_back_to_ready_and_never_restarts`; `exit_rule_tests` pass on the tree and fail on a doctored `lib.rs` with a bare `prevent_exit` |
| AC-7 | pass | Rust: full golden pinned (this spec merged after SPEC-0019), `settings::tests_updater` (default true for a missing and an old file, last field, strict patch). Vitest: fieldset order "Armazenamento" → "Atualizações" → "Sobre" in both locales; `settings.test.ts`, guard fixtures |
| AC-8 | pass | `capabilities.test.ts`: settings set (17), main has status + apply only, onboarding none, no `updater:`/`process:` anywhere; Rust `csp_has_no_remote_origin` |
| AC-9 | pass | Debug bundle (ad-hoc, every data override in a temp folder, `BREATHBAR_FAKE_FDA=granted`, no endpoint): log `updater: unavailable (DevBuild)`; `lsof -nP -i -a -p <pid>` empty after 2 min; `sample` lists no `updater` thread (sampler, scanner, log, tokio workers only) |
| AC-10 | pass | `footer-update.test.tsx`, `update-store.test.ts`, `updates-group.test.tsx`, `update.test.ts` (every `Why` non-empty in both locales, every key in both catalogs), `locales.test.ts` parity |
| AC-11 | pass | Ran `make-updater-fixtures.sh` twice (`TMPDIR` in the scratch folder): its temp folder is gone after each run, no `secret key` in the output, `check-no-private-keys.sh` green; the second run's fixtures (committed) pass AC-4 |
| AC-12 | Pass | 2026-12-20, agent on the owner's Mac with the project identity (SPEC-0024 done): `scripts/updater-e2e.sh` → two signed debug bundles (DR `certificate root = H"837aebe8…45fa"`), 0.0.0 in a `mktemp -d` install dir checked the local endpoint, downloaded, verified, installed and relaunched as 0.0.1, which sampled within 30 s; installed bundle 0.0.1, no quarantine, `check-signature.sh` 8/8, DR unchanged; `PASS: AC-12/AC-13 (agent mode)`. The first attempt died with "is not running": the script's temp path kept macOS TMPDIR's trailing "/" ("T//…"), so `pgrep -f` never matched; fixed with `pwd -P` and a regression test (§8) |
| AC-13 | Pass | Same run: RSS idle 91,312 KB, Ready 108,976 KB (+17,664 KB) with a 13,215 KB package: growth ≤ package + 5 MB (18,335 KB). File limits as before |
| AC-14 | Pass | 2026-12-20: key `99FFF3C4B8AFBF6C` created, pubkey committed and pinned (AC-1), the two minisign secrets in `signing`, policies `main` + `v*` (SPEC-0021 AC-10, verified with read-only `gh api`). Backup complete: the private Google Drive folder "Projetos/Breathbar/Chave de atualização (updater)" holds the key (owner upload, 348 bytes), password, `.pub` and README; the local output folder is in the Trash |
| AC-15 | Pass | 2026-12-20 on the owner's Mac (macOS 27.0.1), `scripts/updater-e2e.sh --owner` driven by the agent with the owner present: signed 0.0.0 installed into /Applications with `ditto` (no quarantine, as `scripts/install.sh`), the owner turned on Full Disk Access (log `fda=Granted`), relaunched against the local endpoint; `update: found 0.0.1` → `ready` → the owner clicked Reiniciar para atualizar → `update: installed 0.0.1, restarting` → `Breathbar 0.0.1 started` → `fda=Granted`; reopened from Finder. Script verdicts: PASS installed 0.0.1, PASS no com.apple.quarantine, PASS check-signature.sh, PASS designated requirement unchanged, PASS Full Disk Access kept, PASS no Gatekeeper prompt (owner: none, also no App Management or password prompt). Two script fixes found on the way (§8): toggling Full Disk Access makes System Settings relaunch the app, and an unanchored `pgrep -f` also matched a monitoring shell whose command line contained the path; matching is now anchored to the binary path. |
| AC-16 | In part; owner to confirm (does not block O-7) | Owner's Mac, `~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log` (UTC), real endpoint. 2026-12-22: `update: found 1.0.1` 15:30:44, `update: ready 1.0.1` 15:30:47, `update: installed 1.0.1, restarting` 20:43:20, `Breathbar 1.0.1 started` 20:43:21; `/Applications/Breathbar.app` is 1.0.1 with only `com.apple.provenance` (read on 2026-12-24). The same path took 0.1.0-rc.1 to 1.0.0 on 2026-12-21 (`installed 1.0.0, restarting` 15:30:29, started 15:30:30), and 1.0.1 to 1.0.2 on 2026-12-27 (`installed 1.0.2, restarting` and started, both 18:03:19). Not proven by the log: no Gatekeeper, App Management or password prompt (owner). Differences from the AC: that 1.0.0 came from the updater, not from the terminal installer or the manual path; Full Disk Access was `Denied` before and after, so "keeps FDA" rests on AC-15 |

Extra (not an AC): the same debug bundle with `BREATHBAR_UPDATER_ENDPOINT` →
`serve-static.ts` on 127.0.0.1 (fixture manifest 1.2.3, `test.pub` via
`BREATHBAR_UPDATER_PUBKEY`, `NO_ESCALATION=1`, no auto-apply): `update:
checking` exactly 60 s after start, plugin chose `darwin-aarch64-app`, `update:
found 1.2.3`, `update: ready 1.2.3`; the server saw one `GET /latest.json` and
one asset `GET`. Nothing was installed (no click). Visual: the footer row and
the "Atualizações" group checked in the Vite preview (`?update=ready|error|…`)
in both locales and at Muito grande.

## 8. Implementation log

- **2026-12-20, owner run (AC-15):** two more `updater-e2e.sh --owner` fixes. (1) Turning on Full Disk Access makes System Settings quit and reopen Breathbar, so the owner's "quit" can be undone; the agent quits it before continuing (documented in the prompt flow). (2) `pgrep -f "$apps/Contents/MacOS/"` also matched any process whose command line merely contained that path (the agent's monitoring shell), so `quit_seen` never became true; every `pgrep -f`/`pkill -f` in the script is now anchored with `^`. Rerun: all six checks PASS.
- **2026-12-20, first run on the owner's Mac:** `scripts/updater-e2e.sh` died at AC-13 with "is not running" although 0.0.0 had started: macOS's `TMPDIR` ends with "/", so the temp path was "…/T//breathbar-updater-e2e…" and `pgrep -f` never matched the running binary ("…/T/breathbar-updater-e2e…"). The temp path is now made canonical with `pwd -P`; a regression test in `src/test/updater-e2e-checks.test.ts` fails on the old line. The rerun passed AC-12 and AC-13.
- **Modules** as §3.12: `updater/{mod,env,schedule,machine,source,status}.rs`
  and their tests; `config_tests.rs`, `exit_rule_tests.rs`,
  `mock_server_tests.rs` (child of `source.rs`, it drives `PluginSource`).
- **Deviations (small, in the spirit of the spec):**
  - `Source::download` returns the verified bytes and the machine builds
    `Staged { found, bytes }`; `Found<U>`/`Staged<U>` are generic over the
    plugin's `Update` so the fake needs no plugin types.
  - `env::prepare` is generic over `Runtime` (tests run it on the mock
    runtime) and delegates to `prepare_with(ctx, exe, debug, endpoint,
    pubkey)`; the release endpoint is `env::ENDPOINT`, which AC-1 checks
    against `tauri.conf.json`. `prepare` runs before the log plugin exists, so
    `updater::start` logs the availability.
  - The thread computes `schedule::remaining(now, started, last, auto)`
    (`due_in` with the startup delay counted from the thread start) and waits
    `schedule::wait(..)` = `min(.., MAX_WAIT)`; with `auto` off or a package
    staged it blocks on `recv()` with no timeout (no wake-ups at all).
  - `Attempt` keeps the last attempt only: a failure right after a success
    makes the panel rule "stale" (it can check again after 15 min). A check
    whose download fails counts as a failed attempt (retry in 4 h).
  - Loopback endpoints (debug only) call `no_proxy()`, so a system proxy
    cannot capture the local test server.
  - `PrefsChanged` is sent from `settings::apply`'s steps 4–8 when
    `autoCheckUpdates` changed; `panel::show` sends `PanelWillShow` before
    `apply_frame`. `Installing` hides the panel with `HideReason::Escape`.
  - The status line uses `settings-note` styling and is always present (empty
    before the first answer and in a fresh `idle`); the restart button and
    the install-error line are shared with the footer (`RestartButton`,
    `InstallError` in `footer-update.tsx`).
  - The save error line now follows "Atualizações" (the last group that saves
    through the queue).
  - The launch line `Breathbar {v} started` now prints the bundle's version
    (`package_info().version`, i.e. `tauri.conf.json` or a `--config`
    override) instead of Cargo's: the e2e builds set 0.0.0 / 0.0.1 through
    `--config` while `Cargo.toml` stays 0.0.0, and AC-12 looks for
    "Breathbar 0.0.1 started". Releases keep both equal (SPEC-0021 version
    sync).
- **Settings height:** "Atualizações" in `ready` with the install error,
  measured in the Vite preview at 440 pt (pt-BR, mode C, 3 muted apps,
  approval note): group + gap 207 / 261 / 317 pt, so `height_for` 1500 / 1860
  / 2170 (was 1290 / 1595 / 1850). Every size clamps and scrolls on a 900 pt
  screen.
- **Problem found:** a debug relaunch loses the `--env` overrides
  (`request_restart` → `/usr/bin/open -n -g`, LaunchServices does not pass the
  caller's environment). `updater-e2e.sh` therefore stops the relaunched 0.0.1
  as soon as it has logged its start and a sampler sample (before the
  scanner's 120 s launch delay); the owner checklist says it runs briefly with
  the real settings. Not an issue for real updates.
- **Vitest:** the footer now reads `get_update_status` at mount, so one
  verdict-card test that counted every `console.error` filters the update
  feed's message.
- **Code review fixes (2026-12-20):**
  - `updater-e2e.sh`: the AC-12 sampler check matched 0.0.0's own debug
    `sampler: sample` lines (same log file, offset taken before 0.0.0
    launched), so it passed as soon as 0.0.1 logged its start; it now only
    counts a sample after the "Breathbar 0.0.1 started" line, and fails if
    none comes within 30 s of seeing that line (AC-12's bound, which was not
    timed before).
  - `updater-e2e.sh`: with `APPLY_WHEN_READY`, `Ready` lasts one channel
    round trip, so the 1 s RSS loop never sampled it and AC-13 compared
    Checking/Downloading/Installing samples instead. AC-13 now has its own
    run without the hook (Idle at 55 s, Ready 2 s after `update: ready`), then
    the app is quit and relaunched with the hook for AC-12. Adds a second
    60 s startup delay to the agent run.
  - Both checks moved to `scripts/lib/updater-e2e-checks.sh`
    (`log_relaunched`, `log_sampled_after_start`, `wait_until`; `grep
    >/dev/null` instead of `grep -q` so a large log cannot SIGPIPE `tail`
    under `pipefail`), tested by `src/test/updater-e2e-checks.test.ts`
    (canned logs, plus the script's run order).
  - Status race: `get_update_status` (async command, pool thread) and
    `update:changed` had no order, and the bootstrap read started before the
    listeners resolved, so a stale `Downloading` reply could overwrite a
    sticky `Ready` (Settings has no `panel:will-show` re-read). The payload
    is now `Stamped { seq, ..status }` (`seq` bumped in `publish`); the
    store's `receive(status, seq)` drops `seq` at or below the held one, and
    the bootstrap read waits for both `listen` promises. Regression tests in
    `update-store.test.ts` (stale reply, bootstrap order),
    `update.test.ts` (`parseStamped`) and `status.rs` (serialisation).
- **Rebase on SPEC-0020/0021/0023 (2026-12-20):** rebased after SPEC-0021
  (#33), SPEC-0023 (#34) and SPEC-0020 (#35). Conflicts: CHANGELOG, devlog
  and specs indexes, roadmap, this spec's §9 (SPEC-0021's review row kept),
  `build.rs`, `capabilities/main.json`, `lib.rs` (`storage_actions` and
  `updater` commands both registered, 0022's builder/plugin/setup shape kept)
  and `src/dev/preview.ts` (both mocks). Settings: SPEC-0020 changes no
  setting, so the golden and field order (`autoCheckUpdates` last) stand.
  `height_for` re-measured on the rebased tree (Vite preview, 440 pt, mode C,
  3 muted apps, approval note, `update=error`; `main.settings-scroll`
  scrollHeight): pt-BR 1437 / 1789 / 2091, en 1418 / 1721 / 2015 pt, so
  1500 / 1860 / 2170 keep 63–79 pt of margin; unchanged.
- **Reconciled with SPEC-0021's release scripts:** the review of SPEC-0021
  rewrote §3.2/§3.9 (release `bundle.sh` → `package.sh` `tar` →
  `updater-sign.sh --app-version`), but `updater-e2e.sh` still made its
  archive with `createUpdaterArtifacts` (tauri's own tar, which SPEC-0021 no
  longer uses and says must not be set) and the fixtures used a plain `tar`
  without `--no-xattrs`/`--no-mac-metadata`/root ownership. Fixed: the recipe
  moved to `updater_tgz` in `scripts/release/lib.sh` (`package.sh` calls it),
  `make-updater-fixtures.sh` and `updater-e2e.sh` use it and sign with
  `tauri signer sign --app-version`; the e2e checks the `.sig` key number and
  `version:` comment with `lib.sh`'s decoders. Fixtures regenerated (new
  throwaway `test.pub`; no pinned key number depends on it); the mock server
  serves the archive at SPEC-0021's asset name
  `Breathbar_1.2.3_aarch64.app.tar.gz`. `scripts/release/dry-run-local.sh`
  passes with the shared recipe (one top-level `Breathbar.app`, no
  AppleDouble files, same CDHash in zip/tar.gz/DMG, `.sig` key = pubkey,
  `version:0.0.0`). `updater-e2e.sh` itself still needs the SPEC-0024
  identity (owner, AC-12/AC-13 unchanged).
- **Owner mode follows the terminal installer (2026-12-20):** after SPEC-0023's
  amendment (#46: macOS 27 trashes un-notarized browser downloads, no Open
  Anyway; the READMEs lead with `scripts/install.sh`), `updater-e2e.sh
  --owner` no longer serves a DMG or asks for Safari and `xattr`: it `ditto`s
  0.0.0 into `/Applications` itself, checks quarantine and signature, opens
  it, waits for the FDA grant and the quit, relaunches with the endpoint
  overrides, and ends with six `PASS`/`FAIL` lines; "FDA kept" is read from
  the real log past a recorded offset (`log_fda_after_update`). Prompts go
  through `owner_reply` (stdin, or `BREATHBAR_E2E_AUTOCONTINUE_FILE`).
  Vitest: canned-log cases for the FDA check, the prompt modes and the owner
  block's shape. Real data, `/Applications`, TCC: the agent runs it only when
  the owner is present and asks, and never does the TCC clicks,
  authentication or the Gatekeeper answer itself. The offset is rotation-safe
  (`log_mark`/`log_since`, inode + size).
- Dependencies: `tauri-plugin-updater = "2.14"` (2.14.1, FR-65; pulls
  `reqwest`/`rustls`, `minisign-verify`, `tar`, `flate2`, `zip`); dev-dependency
  `tauri` with feature `test` (same 2.13.1). No npm package.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M6 planning. Decisions: Rust-only updater with no WebView plugin permissions; `request_restart` instead of `tauri-plugin-process`; `requireSignedVersion: true`; `createUpdaterArtifacts` only via an overlay config; check 60 s after start, every 24 h (4 h after failure), on panel open when stale; in-memory staging, install on click; `autoCheckUpdates` default on; debug-only endpoint/pubkey/apply hooks; mock-server Rust test and signed-bundle end-to-end test; owner creates the minisign key |
| 2026-12-20 | Revised after independent review: key script, key layout and `plugins.updater.pubkey` owned by SPEC-0021 §3.5 alone, no committed `.pub` or overlay file (§2, §3.2, §3.12); §3.9 rewritten as a citation of SPEC-0021 §3.6/§3.7 (split build + `bun tauri bundle`, `Breathbar_V_aarch64.app.tar.gz`, `latest.json` with `darwin-aarch64-app` + `darwin-aarch64`); no `""` placeholder: pubkey absent until the owner run, AC-1 passes in both valid states, `Why::NoKey`, plugin registered only with a key via `env::prepare` (§3.1-9, §3.3); pubkey is the `.pub` content as is (§3.1-10, AC-1, fixtures); e2e builds pass version and throwaway pubkey after `--`, temp overlay, SPEC-0021 asset names, mismatch check, user-owned install dir, `NO_ESCALATION` hook, 90 s watchdog, no prompt answered (§3.4, §3.8, AC-12); owner pre-release `updater-e2e.sh --owner` (browser-downloaded DMG, `/Applications`, Open Anyway, FDA, App Management) as AC-15, satisfying M6 exit 2/3 for v1.0.0, AC-16 a later confirmation (§3.8, §4, §6); every `Why` maps to a string (§3.7, §3.11, AC-10); `Source::restart` and `exit_rule_tests.rs` make AC-6 testable (§3.4); AC-14 points at SPEC-0021 AC-10 (incl. `v*` tag policy) | Independent review findings; verified against tauri-cli 2.13.1 `bundle.rs`, `tauri-plugin-updater` 2.14.1 `config.rs`/`lib.rs`, tauri 2.13.1 `plugin.rs`, SPEC-0021, SPEC-0024 §3.5, process doc autonomous mode |
| 2026-12-20 | Cross-spec consistency pass (M5/M6) | Settings: `autoCheckUpdates` last, after SPEC-0019's `scanDownloads`/`scanNodeModules`; fieldsets "Início de sessão" → "Armazenamento" → "Atualizações" → "Sobre"; soft merge with SPEC-0019 (second to merge pins the full golden, both goldens written out, and retunes `height_for`) (header, §3.6, §3.7, AC-7). Release gate wording matches SPEC-0021 (pubkey present, non-empty, decodes with the AC-1 decoder) (§3.2, §3.9). Release sequence: AC-15 runs before v1.0.0 is published and satisfies M6 exits 2/3; AC-16 is the post-release confirmation SPEC-0023 O-5/O-6 cite (header, AC-15, AC-16, §6 hand-offs marked done) | Verified cross-spec findings (settings slot collision with SPEC-0019, release gate wording, owner sequence) |
| 2026-12-20 | §3.2 and §3.9 follow SPEC-0021 §3.13: release `bundle.sh` makes only the unsigned app (no overlay, no secrets), `package.sh` makes the tar.gz, `updater-sign.sh` the `.sig` with `--app-version` | SPEC-0021 code review: its job-layout amendment changed how the archive and signature this spec consumes are made |
| 2026-12-20 | Implemented; status In progress (owner checks pending) | AC-1–AC-11 pass, AC-13 in part, AC-12 blocked by the missing signing identity (owner); deviations in §8 (`Source::download` returns bytes, generic `prepare_with`, `remaining`/`wait` helpers, last-attempt-only panel rule, loopback `no_proxy`, relaunch loses debug env overrides); merged after SPEC-0019: full golden pinned, `height_for` 1500 / 1860 / 2170 |
| 2026-12-20 | Code review fixes | `updater-e2e.sh`: AC-12 counts only sampler ticks after the 0.0.1 start line, within 30 s; AC-13 measures `Ready` in its own run without `APPLY_WHEN_READY`; checks in `scripts/lib/updater-e2e-checks.sh` with Vitest tests (§3.8, AC-13). `get_update_status`/`update:changed` carry a `seq` (`Stamped`), the store drops older values and bootstraps after its listeners (§3.5, §3.7). Details in §8 |
| 2026-12-20 | Rebased after SPEC-0020/0021/0023; e2e and fixture scripts use SPEC-0021's archive recipe (`updater_tgz`) and `tauri signer sign --app-version` instead of `createUpdaterArtifacts` (§3.2, §3.8, §8) | SPEC-0021's amended job layout makes the release tar.gz with `tar` in `package.sh`; the tests must exercise the same archive |
| 2026-12-20 | Owner's pubkey committed (SPEC-0021 AC-10); AC-1 pins `EXPECTED_KEYNUM` = `99FFF3C4B8AFBF6C`; §7 AC-1/AC-14 rows and the debug build row updated | SPEC-0021 owner step done; AC-1 asks the agent to pin the key number with the commit |
| 2026-12-20 | AC-14 Pass: updater key backup complete (private Google Drive folder) | Owner added `breathbar-updater.key`; sizes checked; local folder in the Trash |
| 2026-12-20 | §3.8 owner mode and AC-15/AC-16: the first install removes the quarantine with `xattr` instead of Open Anyway | SPEC-0023 §3.11: on macOS 27 a browser-downloaded, un-notarized app is moved to the Trash with no Open Anyway; `updater-e2e.sh --owner` prompt updated |
| 2026-12-20 | §3.8 owner mode, AC-15, §6: the script installs 0.0.0 into `/Applications` with `ditto` (no quarantine, as `scripts/install.sh`) instead of a browser-downloaded DMG + `xattr`; FDA kept is checked automatically from the `privacy: fda=` log line after the relaunch; `PASS`/`FAIL` lines; prompts accept `BREATHBAR_E2E_AUTOCONTINUE_FILE` (atomic write, stale file removed); the agent may drive owner mode only when the owner is present and asks; log reads survive a 5 MB rotation | SPEC-0023 amendment (#46): the terminal installer is the primary install path on macOS 27; an agent can relay the owner's answers while the owner clicks |
| 2026-12-20 | AC-12, AC-13 Pass on the owner's Mac; `updater-e2e.sh` temp path made canonical (`pwd -P`) | The trailing "/" of macOS TMPDIR broke `pgrep -f`; regression test in `src/test/updater-e2e-checks.test.ts` |
| 2026-12-20 | AC-15 Pass (owner run); `pgrep -f`/`pkill -f` anchored in `updater-e2e.sh` | M6 exit criteria 2 and 3 met on the owner's Mac |
| 2026-12-21 | AC-16 marked "after publishing" (does not block O-7, tracked as O-5b); status says every pre-publish AC passes | Owner approved the O-7 rule: O-7 needs every P0/P1 to map to a spec whose pre-publish ACs pass; post-publish ACs are tracked under O-4/O-9/O-5b ([requirements sweep](../process/requirements-sweep-v1.0.md)) |
| 2026-12-21 | Cross-references fixed: SPEC-0023 O-5b (not O-5/O-6) tracks AC-16 (header, AC-16, §6); §6 App Management risk marked answered by AC-15 | Docs refresh |
| 2026-12-24 | §3.11: `update.status.failedManual`, shown after a failed check when the automatic check is off | Post-release audit: the line promised "Vou tentar de novo mais tarde", which only the automatic check does |
| 2026-12-24 | AC-16: the log lines of the real v1.0.0 → v1.0.1 update recorded in §7; the box stays open for the owner's confirmation (no prompt) | The update ran on 2026-12-22, after the last docs PR; post-release audit |
| 2026-12-27 | §7, AC-16: the real v1.0.1 → v1.0.2 update recorded; the box stays open | [Release 1.0.2](../devlog/2026-12-27-release-1.0.2.md) |
