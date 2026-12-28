# Roadmap

Milestones are small and end in something you can run. Each milestone lists its
**specs** (written before code, see [process](process/spec-driven-development.md)),
the requirements it covers, and **exit criteria** that must be checked before it
is marked done. Progress is tracked here, in each spec's Status line
([spec index](specs/README.md)) and in the [owner checklist](owner-checklist.md).

**Release policy.** The owner wanted to start using Breathbar only when the
whole roadmap was done, so there were **no public releases before v1.0.0**.
M0–M5 ended in internal checkpoints: a build that runs on the owner's Mac and
proves the milestone, nothing published. Releases are free: self-signed, not
notarized, on GitHub Releases
([ADR-0011](architecture/decisions/0011-free-distribution-self-signed.md)).

Status legend: ⬜ not started · 🟨 in progress · ✅ done. For M0–M6, 🟨 means
that all the work is merged and **shipped in v1.0.0**; the milestone only waits
for owner checks on a real Mac. The same is true of a spec marked "In progress
(owner checks pending)": the process keeps a spec open until its owner checks
are done.

**Where things stand (2026-12-27).** Breathbar is public: v1.0.0 since
2026-12-21, v1.0.1 since 2026-12-22 and v1.0.2, the current version, since
2026-12-27. Every spec from 0001 to 0029 is implemented and merged. v1.0.0 went
out before some of its planned owner steps were recorded as done, and v1.0.2
before anyone had installed it; see the release exceptions for
[v1.0.0](#release-exception-v100) and [v1.0.2](#release-exception-v102). What is
left is owner checks and a few release follow-ups, in one short list at the top
of the [owner checklist](owner-checklist.md). In the exit criteria below, ticked boxes
are done and every open box is marked **owner step**.

| Milestone | Theme | Release | Status |
| --- | --- | --- | --- |
| M0 | Foundation: app shell, tray, empty panel, CI | — | 🟨 shipped in v1.0.0; owner checks left |
| M1 | Live metrics in the menu bar | — | 🟨 shipped in v1.0.0; owner checks left |
| M2 | Health engine (verdict + reasons) | — | 🟨 shipped in v1.0.0; owner checks left |
| M3 | Panel UI v1 | — | 🟨 shipped in v1.0.0; owner checks left |
| M4 | Actions, notifications, settings, launch at login, signing identity | — | 🟨 shipped in v1.0.0; owner checks left |
| M5 | Storage insights | — | 🟨 shipped in v1.0.0; owner checks left |
| M6 | Release pipeline, updater, install guide | **v1.0.0** (first public release) | 🟨 v1.0.0 public 2026-12-21, v1.0.1 public 2026-12-22, v1.0.2 public 2026-12-27; owner checks left |
| M7 | Windows and Linux | previews first, public on the website | 🟨 built 2026-12-25; real computers open |
| Later | Rich hover card, history, GPU, cleanups, … | — | — |

---

## M0 — Foundation

Goal: a Breathbar app that lives in the menu bar and opens an empty panel, with CI
guarding every PR.

Specs (implemented in the order 0001 → 0003 → 0002, one PR each):
- [`SPEC-0001`](specs/SPEC-0001-project-scaffold.md) Project scaffold (Tauri 2 +
  React + Bun, `rust-toolchain.toml`, strict TS, Vitest, strict CSP, `bunfig.toml`
  with 7-day `minimumReleaseAge`) — implemented; reopened 2026-12-21, owner
  checks AC-6, AC-7 pending (one Web Inspector session on a `--debug` bundle,
  with SPEC-0002 AC-19)
- [`SPEC-0003`](specs/SPEC-0003-continuous-integration.md) CI (frontend checks on
  `ubuntu-latest`; `cargo fmt`, `clippy -D warnings`, `cargo test` and a production
  app build on `macos-26`; locale key parity), Dependabot, ruleset on `main`
  — implemented; AC-10 pending (Insights › Dependabot page, owner; Dependabot's
  first PR passing CI, agent re-check)
- [`SPEC-0002`](specs/SPEC-0002-menu-bar-and-panel.md) Menu bar item and panel
  window (NSPanel via `tauri-nspanel`, positioning under the icon, hide on
  blur/Esc, accessory activation policy, reopen-opens-panel) — implemented;
  owner checks pending (§7)

Covers: FR-1, FR-10, FR-11, FR-66, NFR-2 (no keep-alive hacks), NFR-4 (strict CSP),
NFR-5 (baseline), NFR-6 (first slice), NFR-7, NFR-8, NFR-10 (standing rule for all
milestones).

Exit criteria:
- [ ] A built app shows a template icon; clicking toggles a panel under it on the
      built-in display, over full-screen apps and on every Space (an external
      display is checked too when one is available; otherwise recorded as not
      verified) — **owner step** (SPEC-0002 owner checks)
- [ ] No Dock icon; reopening the app from Finder opens the panel — **owner
      step** (SPEC-0002 AC-6)
- [ ] Strict CSP verified in Web Inspector on a `--debug` bundle (no CSP
      violation, `window.__TAURI__` undefined) — **owner step** (SPEC-0001
      AC-6, AC-7; SPEC-0002 AC-19)
- [x] CI green on a PR; ruleset on `main`
- [x] Devlog entry with setup problems and solutions
      ([SPEC-0001](devlog/2026-12-20-spec-0001-scaffold.md),
      [SPEC-0002](devlog/2026-12-20-spec-0002-menu-bar-panel.md),
      [SPEC-0003](devlog/2026-12-20-spec-0003-ci.md))

## M1 — Live metrics in the menu bar

Goal: real numbers, collected cheaply in Rust, visible in the icon and tooltip.

Specs:
- [`SPEC-0004`](specs/SPEC-0004-sampler-and-collectors.md) Sampler & collectors (memory pressure, VM stats, swap, CPU total,
  thermal, low power, uptime, disk available/real free; scheduler with sleep/wake)
  — implemented; owner checks pending
- [`SPEC-0005`](specs/SPEC-0005-process-snapshot.md) Process snapshot (sysinfo + `phys_footprint`, app grouping, names;
  the icon cache moved to SPEC-0011, M3) — implemented; owner checks pending
- [`SPEC-0006`](specs/SPEC-0006-tray-rendering-and-i18n.md) Tray rendering (icon states, modes A and B, tooltip, accessibility
  label, dedupe) and shared i18n catalog bootstrap — implemented; owner checks
  pending

Covers: FR-2, FR-3 (A, B), FR-4, FR-5, NFR-1, NFR-2, NFR-3, NFR-6.

Exit criteria:
- [ ] Accuracy checklist: memory pressure color, per-process footprint (± 10%) and
      available disk match Activity Monitor / Finder — **owner step** (SPEC-0004,
      SPEC-0005 owner checks)
- [x] Breathbar's own average CPU < 1% over 10 min with panel closed (measured:
      0.117% with sampler and tray, SPEC-0006 AC-20)
- [ ] Tooltip in pt-BR and English — **owner step** (SPEC-0006 AC-14 on the
      real icon; the strings and their locale tests are merged)

## M2 — Health engine

Goal: the [health model](product/health-model.md) implemented as pure, tested Rust.

Specs:
- [`SPEC-0007`](specs/SPEC-0007-health-engine.md) Health engine (dimensions, thresholds, hysteresis, reason ranking,
  transient-cause dictionary, system bucket) — implemented; owner checks pending
- [`SPEC-0008`](specs/SPEC-0008-disk-forecast.md) Disk forecast (daily samples in a local JSON file, linear trend) — done

Covers: FR-43, health-model sections 1–5.

Exit criteria:
- [x] Table-driven tests for every rule, including boundaries and hysteresis exits
      (SPEC-0007 AC-1 to AC-15, SPEC-0008 AC-1 to AC-13)
- [ ] Icon/tooltip driven by the engine; a manual stress test (e.g. open many
      browser tabs, `yes > /dev/null` × N) flips the verdict and recovers after 3 min.
      On a Mac whose storage is already Low the verdict is Strained before the
      test, so the flip is met by the `health: cpu` transition and the
      `tray: process elevation on/off` lines (SPEC-0007 D13). The agent run passed
      that way (SPEC-0007 §7: CPU Strained at T0 + 134 s, back to Ok at T1 + 184 s);
      this box is ticked when the owner accepts the substitution or runs AC-24 on
      a Mac with storage Ok — **owner step** (owner checklist, SPEC-0007 / SPEC-0008)

## M3 — Panel UI v1

Goal: the panel from the [UX spec](product/ux-spec.md) with live data.

Specs:
- [`SPEC-0009`](specs/SPEC-0009-panel-shell-and-tokens.md) Panel shell & design
  tokens (light/dark, text sizes, a11y baseline) — implemented; owner checks
  AC-20 (trackpad half), AC-25…AC-27 pending
- [`SPEC-0010`](specs/SPEC-0010-verdict-and-reasons.md) Verdict card + reasons —
  implemented; owner checks AC-17, AC-18 pending (the verdict is only spoken
  since SPEC-0025)
- [`SPEC-0011`](specs/SPEC-0011-top-apps.md) Top apps (Memory/CPU switch,
  grouping, expand to processes; app icons and their cache, moved from
  SPEC-0005) — implemented; owner checks AC-11 (hover tooltip), AC-15 (owner
  part; the agent part passed 2026-12-21), AC-20, AC-21 pending (two cards, no
  switch, since SPEC-0025)
- [`SPEC-0012`](specs/SPEC-0012-storage-summary.md) Storage summary (bar, free,
  forecast line, footer links, `open_system_settings` / `open_activity_monitor`)
  — implemented; owner checks AC-15 (footer links from the icon), AC-16
  (keyboard on the bundle), AC-19 pending; the bar, the forecast line and the
  manage button were removed by SPEC-0025, so AC-12 (light) and AC-20 are
  dropped
- [`SPEC-0013`](specs/SPEC-0013-settings-window.md) Settings window v1 (language,
  text size, display mode) — implemented; on-screen checks AC-12…AC-22 (part)
  and owner checks AC-24, AC-25 pending

Covers: FR-12…FR-16, FR-18…FR-20, FR-61…FR-63, NFR-5.

Exit criteria:
- [ ] VoiceOver walk-through of the panel; keyboard-only navigation works —
      **owner step** (SPEC-0009 AC-26 and the M3 specs' owner checks)
- [ ] Contrast checked in light and dark — **owner step** (SPEC-0009 AC-27; the
      token contrast tests are merged)
- [ ] Memory with panel closed for 10 min < 150 MB total (app + WebView) —
      **owner step**: the agent measured 57 MB with the panel shell (SPEC-0009
      AC-24); repeat with every section in place
- [ ] Accuracy checklist (NFR-3) repeated with the panel's numbers — **owner step**
- [ ] Checkpoint: a local `bun tauri build` bundle runs on the owner's Mac (not
      published) — **owner step**

## M4 — Actions, notifications, settings, signing identity

Specs:
- [`SPEC-0014`](specs/SPEC-0014-quit-and-force-quit.md) Quit / force quit with
  deny-list and confirmations — implemented; on-screen checks AC-11…AC-14 and
  AC-16 (part), and owner checks AC-17…AC-19 pending
- [`SPEC-0015`](specs/SPEC-0015-notifications.md) Notification policy & delivery
  (plain notifications via plugin) — implemented; live delivery checks
  AC-14…AC-20 are owner checks (pending)
- [`SPEC-0016`](specs/SPEC-0016-launch-at-login-and-onboarding.md) Launch at
  login (`SMAppService`) and onboarding screen — implemented; the onboarding
  was removed by [`SPEC-0026`](specs/SPEC-0026-remove-onboarding.md) (owner
  decision 2026-12-21); on-screen checks AC-16, AC-19 (Settings) and owner
  checks AC-20, AC-24…AC-26 pending
- [`SPEC-0017`](specs/SPEC-0017-display-modes-c-and-d.md) Display modes C and D
  — implemented (owner checks pending)
- [`SPEC-0024`](specs/SPEC-0024-self-signed-identity.md) Self-signed code-signing
  identity: create the certificate, back it up, local signing script, CI secret
  (runbook: [code signing](process/code-signing.md))
  ([ADR-0011](architecture/decisions/0011-free-distribution-self-signed.md))
  — done (identity created and backed up, AC-10 on the owner's Mac 2026-12-20)
- A future spec (conditional, no number yet) UNUserNotificationCenter delivery;
  written only if SPEC-0015 AC-14 or AC-20 fails. It was called SPEC-0025 here
  until that number went to the visual refresh (M6)

Covers: FR-3 (C, D), FR-30…FR-32, FR-50, FR-51, FR-60, FR-64, NFR-9 (identity), NFR-11.

Exit criteria:
- [x] Notification policy unit-tested (hysteresis, cooldown, daily cap) — SPEC-0015 AC-1…AC-6
- [ ] Quitting an app with unsaved changes shows its own save dialog (graceful)
      — **owner step** (SPEC-0014 owner checks)
- [ ] Launch at login and notifications verified on a bundle signed with the
      project certificate (`scripts/sign-local.sh`, release or `--debug`; same
      designated requirement, SPEC-0024 AC-9); fallbacks applied or, for
      notifications, the conditional UNUserNotificationCenter spec started —
      **owner step** (needs the SPEC-0024 identity; SPEC-0015 and SPEC-0016
      owner checks)
- [x] Two builds signed with the same certificate report the same designated
      requirement (`codesign -d -r-`) (SPEC-0024 AC-9, 2026-12-20)

## M5 — Storage insights

Specs:
- [`SPEC-0018`](specs/SPEC-0018-category-scanner.md) Category scanner (rules in [storage scanning](architecture/storage-scanning.md)) — implemented, owner checks pending
- [`SPEC-0019`](specs/SPEC-0019-full-disk-access.md) Full Disk Access flow and "places I can't see" — implemented, owner checks pending
- [`SPEC-0020`](specs/SPEC-0020-storage-section-v2.md) Storage section v2 (categories, Show in Finder) — implemented, owner checks pending

Covers: FR-17, FR-33, FR-40…FR-42.

Exit criteria:
- [ ] Full scan of a typical home folder completes in background without noticeable
      impact; results cached — **owner step** (SPEC-0018 owner checks)
- [ ] No TCC prompt appears unless the user opts in — **owner step** (SPEC-0018
      AC-13, SPEC-0020 AC-12a on a signed build; see the 2026-12-20 Media &
      Apple Music incident in the [M6 wrap-up devlog](devlog/2026-12-20-m6-wrap-up.md))
- [ ] Accuracy checklist (NFR-3) repeated, including category sizes vs Finder —
      **owner step** (SPEC-0020 AC-13a/AC-13b)
- [x] Full Disk Access granted to one signed build is still granted after
      installing a newer build signed with the same certificate (SPEC-0019
      AC-16 = O-6, passed 2026-12-20 through SPEC-0022 AC-15)

## M6 — First public release → **v1.0.0**

Specs:
- [`SPEC-0021`](specs/SPEC-0021-release-workflow.md) Release workflow:
  tag-driven CI, aarch64 DMG + zip signed with the project certificate, SHA-256
  checksums, `latest.json`, version-sync check. No notarization (runbook:
  [releasing](process/releasing.md)) — implemented; it published v1.0.0,
  v1.0.1 and v1.0.2. Open: AC-13 (needs O-4 and the O-7 sign-off)
- [`SPEC-0022`](specs/SPEC-0022-updater.md) In-app updater (minisign) — implemented; every pre-publish AC
  passes (AC-12, AC-13 `updater-e2e.sh`; AC-15 on the owner's Mac 2026-12-20,
  which met exit criteria 2 and 3). The real v1.0.0 → v1.0.1 update ran on the
  owner's Mac on 2026-12-22; AC-16 (O-5b) waits for the owner's confirmation
- [`SPEC-0023`](specs/SPEC-0023-install-guide.md) Install guide led by the
  one-line terminal install script (macOS 27 trashes browser downloads with no "Open
  Anyway", §3.11), a manual zip + `xattr` path, optional Homebrew tap (Q4);
  English only since SPEC-0028
  — implemented; O-3, O-5 and O-6 done, O-2 dropped, O-3a not met (release
  exception below). Open: O-1, O-4, O-9 (AC-11, AC-12, AC-13), optional O-8
  (AC-15 owner part), O-7
- [`SPEC-0025`](specs/SPEC-0025-visual-refresh.md) Visual refresh: cards, thin
  bars, Settings with a sidebar (owner decision 2026-12-21; changed FR-12 to
  FR-14 and FR-16) — implemented; owner check AC-6 (light and dark) pending
- [`SPEC-0026`](specs/SPEC-0026-remove-onboarding.md) Remove the first-launch
  onboarding window (owner decision 2026-12-21; FR-64 removed) — implemented;
  owner check AC-6 (first launch) pending
- [`SPEC-0027`](specs/SPEC-0027-app-icon.md) App icon and final menu bar
  glyphs (Q2) — done
- [`SPEC-0028`](specs/SPEC-0028-website.md) Website with a live demo, short
  README, install guide in `docs/install.md` (site published 2026-12-22) — done
- [`SPEC-0029`](specs/SPEC-0029-memory-level.md) Memory level that matches what
  macOS reports, and a visible reason — implemented 2026-12-25, public
  since v1.0.2; owner check AC-12 (a few days of normal use) pending
- [`SPEC-0037`](specs/SPEC-0037-website-story.md) The website opens with a story —
  built 2026-12-28 on its branch, not published; owner review AC-10 pending

Covers: FR-65, NFR-9.

Exit criteria:
- [ ] On a clean Mac, both install paths (terminal script; manual zip +
      `xattr` before the first open, which replaced DMG + "Open Anyway" after
      macOS 27 trashed the browser download, SPEC-0023 §3.11) work by
      following only the README and the install guide it links to — **owner
      step** (SPEC-0023 O-4)
- [x] An update installed by the updater opens with no Gatekeeper prompt
      (SPEC-0022 AC-15 = O-5, 2026-12-20; AC-16, O-5b, confirms it with real
      releases)
- [x] Full Disk Access survives an update (SPEC-0022 AC-15 = O-6, 2026-12-20)
- [ ] Every P0 and P1 requirement is done (this is the first version the owner
      uses) — **owner step** (O-7 sign-off; table ready:
      [requirements sweep](process/requirements-sweep-v1.0.md))

### Release exception: v1.0.0

This is the only full record of this exception; other docs link here.

SPEC-0023 §3.9 planned O-1, O-3a, O-2, O-5, O-6 and O-7 **before** publishing.
The owner asked for v1.0.0 to be published on 2026-12-21 (PR #58) and it was
published that day at 15:18 UTC. O-5 and O-6 were done. The others were not
recorded as done, and no document says why (written down on 2026-12-24):

| Step | On 2026-12-21 | Now |
| --- | --- | --- |
| O-1, clean test environment | not recorded | open, needed for O-4 and O-9 |
| O-3a, install of the `1.0.0-rc.1` draft in O-1 | not recorded | not met: it was a check before publishing; O-4 tests the install of the public version |
| O-2, screenshots | open | dropped 2026-12-22 (SPEC-0028 §3.6) |
| O-7, requirements sign-off | table ready, not signed | open |

What had passed by then: the `v0.1.0-rc.1` draft installed and opened on the
owner's Mac (SPEC-0021 AC-12) and the updater end-to-end test, with Full Disk
Access kept (SPEC-0022 AC-15), both on 2026-12-20. v1.0.1 was published on
2026-12-22 with the owner's approval (PR #62).

### Release exception: v1.0.2

This is the only full record of this exception; other docs link here.

v1.0.2 was published on 2026-12-27 at 18:00 UTC. Two rules of the
[runbook](process/releasing.md) were set aside, for this release only. The owner
decided it in the agent's session, after being told that nobody had installed the
version and that every Mac with v1.0.1 would be offered it:

- **An agent published it**, not the owner. The rule stands: agents never publish.
- **The checks of the draft on a Mac (§4) were skipped, not passed:**

| Check of the draft | On 2026-12-27 | Now |
| --- | --- | --- |
| Six assets, notes and checksums | passed, from GitHub's own digests | the public files are the same |
| Installs and runs: icon, panel, log lines | skipped | in part, after publishing: the owner's Mac updated from v1.0.1 inside the app at 18:03 UTC, and the log is normal. The icon, the panel and "no prompt" wait for the [owner's word](owner-checklist.md#v102-first-real-run) |
| Full Disk Access still granted | skipped | not shown by that update: Full Disk Access was off before and after. It rests on SPEC-0022 AC-15 (2026-12-20) |

What had passed by then: every check of the release workflow, which reads the
signature, the version and the updater signature of the final files.

## M7 — Windows and Linux

Goal: friends of the owner can install Breathbar on Windows and Linux and say what is
wrong, while nothing changes on a Mac
([ADR-0012](architecture/decisions/0012-windows-and-linux.md), owner request 2026-12-25).

Specs:
- [`SPEC-0030`](specs/SPEC-0030-windows-and-linux-foundation.md) Foundation: how macOS is
  protected, file layout, texts per system, CI jobs, order of the work
- [`SPEC-0031`](specs/SPEC-0031-windows-linux-metrics.md) Metrics and health levels
- [`SPEC-0032`](specs/SPEC-0032-windows-linux-processes-and-quit.md) Processes, app icons,
  quit
- [`SPEC-0033`](specs/SPEC-0033-windows-linux-tray-and-panel.md) Tray, panel and windows
- [`SPEC-0034`](specs/SPEC-0034-windows-linux-storage.md) Storage scan and system links
- [`SPEC-0035`](specs/SPEC-0035-windows-linux-packages.md) Notifications, launch at login,
  preview packages, install guides
- [`SPEC-0036`](specs/SPEC-0036-three-systems-in-public.md) The three systems in the README,
  the website and the docs
- A later spec, no number yet: updates and a joint release on the three systems, after the
  previews were used by real people

Covers: FR-67, FR-68, NFR-8, NFR-12.

Exit criteria:
- [x] CI builds and tests Breathbar on the three systems, and every port pull request shows
      the macOS proof (SPEC-0030 §3.2)
- [ ] A friend installs a preview on Windows and one on Linux by following only the guide —
      **owner step**
- [ ] The tester's checklist is done on Windows 11, on GNOME and on KDE — **owner step**
- [ ] The levels were compared with how the computer felt for a few days, and the numbers of
      SPEC-0031 were kept or changed — **owner step**

## Later (P2 backlog)

- Rich hover card (FR-6), 30-min verdict sparkline
- Notification action buttons via `UNUserNotificationCenter` bridge (FR-52)
- Safe cleanups to Trash (FR-34)
- GPU utilization, battery health, Intel support, user-tunable thresholds
- Global shortcut to open the panel
- VoiceOver press on the status item (SPEC-0002 §6)

## Open questions

| # | Question | Needed by |
| --- | --- | --- |
| Q4 | Homebrew: does Homebrew still accept un-notarized casks in a third-party tap? If yes, ship `guilhermeeng99/tap`; if not, skip Homebrew. **Answered (2026-12-20, [SPEC-0023](specs/SPEC-0023-install-guide.md) §3.7): allowed** (the notarization audit applies only to official taps), but un-notarized casks still get the quarantine attribute; on macOS 27 that means the app is expected to be moved to the Trash with no Open Anyway (SPEC-0023 §3.11), so the tap must be re-tested before it could ship. The cask template and `scripts/render-cask.sh` are ready. **Ship the tap? Owner decision, O-8** in the [owner checklist](owner-checklist.md); moves to Resolved then | M6 |
| Q6 | Is the native tooltip enough for "hover = summary", or should the rich hover card (FR-6) move up? Decide at M1 exit | M1 |

### Resolved

| # | Question | Answer (2026-12-19) |
| --- | --- | --- |
| Q1 | Will we get an Apple Developer Program membership (US$ 99/yr)? | **No.** Free distribution, self-signed, not notarized ([ADR-0011](architecture/decisions/0011-free-distribution-self-signed.md)) |
| Q5 | Bring a basic disk view, launch at login and storage notifications forward to M3? | **No.** Nothing is used before v1.0, so storage insights stay in M5 |
| Q2 | App icon and menu bar glyph design (who draws them?) | **The agent, from the menu bar glyph** (2026-12-22, [SPEC-0027](specs/SPEC-0027-app-icon.md)): the glyphs stay, the icon is the "All good" glyph on the accent green |
| Q3 | Bundle identifier? | `io.github.guilhermeeng99.breathbar` (approved with [SPEC-0001](specs/SPEC-0001-project-scaffold.md), 2026-12-20) |
| Q8 | Should signing arrive by M5, so Full Disk Access can be verified? | **Yes, for free:** the self-signed identity is SPEC-0024 in M4 |
| Q7 | Add a short-window storage rule (e.g. available dropped > 10 GB in 60 min) to catch sudden fills like Docker pulls or Xcode builds? | **No for M2:** daily forecast and the 25/10/5 GB bands only; revisit with real-use data ([SPEC-0008](specs/SPEC-0008-disk-forecast.md) §6, 2026-12-20) |
