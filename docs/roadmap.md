# Roadmap

Milestones are small and end in something you can run. Each milestone lists its
**specs** (written before code, see [process](process/spec-driven-development.md)),
the requirements it covers, and **exit criteria** that must be checked before it
is marked done. Progress is tracked here and in GitHub milestones.

Status legend: ⬜ not started · 🟨 in progress · ✅ done

| Milestone | Theme | Release | Status |
| --- | --- | --- | --- |
| M0 | Foundation: app shell, tray, empty panel, CI | — | ⬜ |
| M1 | Live metrics in the menu bar | — | ⬜ |
| M2 | Health engine (verdict + reasons) | — | ⬜ |
| M3 | Panel UI v1 | **v0.1.0** (dev preview) | ⬜ |
| M4 | Actions, notifications, settings, launch at login | v0.2.0 | ⬜ |
| M5 | Storage insights | v0.3.0 | ⬜ |
| M6 | Signed release, updater, Homebrew | **v1.0.0** | ⬜ |
| Later | Rich hover card, history, GPU, cleanups, … | — | — |

---

## M0 — Foundation

Goal: a Breathbar app that lives in the menu bar and opens an empty panel, with CI
guarding every PR.

Specs:
- `SPEC-0001` Project scaffold (Tauri 2 + React + Bun, `rust-toolchain.toml`,
  strict TS, Vitest, `bunfig.toml` with 7-day `minimumReleaseAge`, Dependabot)
- `SPEC-0002` Menu bar item and panel window (NSPanel via `tauri-nspanel`,
  positioning under the icon, hide on blur/Esc, accessory activation policy,
  reopen-opens-panel)
- `SPEC-0003` CI (`cargo fmt --check`, `clippy -D warnings`, `cargo test`, `tsc`,
  `vitest` on `macos-latest`, plus a check that every locale has every key)

Covers: FR-1, FR-10, FR-11, FR-66, NFR-4 (strict CSP in the scaffold), NFR-7, NFR-8,
NFR-10 (standing rule for all milestones).

Exit criteria:
- [ ] `bun tauri dev` shows a template icon; clicking toggles a panel under it on any
      display and over full-screen apps
- [ ] No Dock icon; reopening the app from Finder opens the panel
- [ ] CI green on a PR; branch protection on `main`
- [ ] Devlog entry with setup problems and solutions

## M1 — Live metrics in the menu bar

Goal: real numbers, collected cheaply in Rust, visible in the icon and tooltip.

Specs:
- `SPEC-0004` Sampler & collectors (memory pressure, VM stats, swap, CPU total,
  thermal, low power, uptime, disk available/real free; scheduler with sleep/wake)
- `SPEC-0005` Process snapshot (sysinfo + `phys_footprint`, app grouping, names,
  icon cache)
- `SPEC-0006` Tray rendering (icon states, modes A and B, tooltip, accessibility
  label, dedupe) and shared i18n catalog bootstrap

Covers: FR-2, FR-3 (A, B), FR-4, FR-5, NFR-1, NFR-2, NFR-3, NFR-6.

Exit criteria:
- [ ] Accuracy checklist: memory pressure color, per-process footprint (± 10%) and
      available disk match Activity Monitor / Finder
- [ ] Breathbar's own average CPU < 1% over 10 min with panel closed (measured)
- [ ] Tooltip in pt-BR and English

## M2 — Health engine

Goal: the [health model](product/health-model.md) implemented as pure, tested Rust.

Specs:
- `SPEC-0007` Health engine (dimensions, thresholds, hysteresis, reason ranking,
  transient-cause dictionary, system bucket)
- `SPEC-0008` Disk forecast (daily samples in the store, linear trend)

Covers: FR-43, health-model sections 1–5.

Exit criteria:
- [ ] Table-driven tests for every rule, including boundaries and hysteresis exits
- [ ] Icon/tooltip driven by the engine; a manual stress test (e.g. open many
      browser tabs, `yes > /dev/null` × N) flips the verdict and recovers after 3 min

## M3 — Panel UI v1 → **v0.1.0**

Goal: the panel from the [UX spec](product/ux-spec.md) with live data.

Specs:
- `SPEC-0009` Panel shell & design tokens (light/dark, text sizes, a11y baseline)
- `SPEC-0010` Verdict card + reasons
- `SPEC-0011` Top apps (Memory/CPU switch, grouping, expand to processes)
- `SPEC-0012` Storage summary (bar, free, forecast line)
- `SPEC-0013` Settings window v1 (language, text size, display mode)

Covers: FR-12…FR-16, FR-18…FR-20, FR-61…FR-63, NFR-5.

Exit criteria:
- [ ] VoiceOver walk-through of the panel; keyboard-only navigation works
- [ ] Contrast checked in light and dark
- [ ] Memory with panel closed for 10 min < 150 MB total (app + WebView)
- [ ] Accuracy checklist (NFR-3) repeated with the panel's numbers
- [ ] Tagged `v0.1.0` (ad-hoc signed dev preview, built locally / CI artifact)

## M4 — Actions, notifications, settings → v0.2.0

Specs:
- `SPEC-0014` Quit / force quit with deny-list and confirmations
- `SPEC-0015` Notification policy & delivery (plain notifications via plugin)
- `SPEC-0016` Launch at login (`SMAppService`) and onboarding screen
- `SPEC-0017` Display modes C and D

Covers: FR-3 (C, D), FR-30…FR-32, FR-50, FR-51, FR-60, FR-64, NFR-11.

Exit criteria:
- [ ] Notification policy unit-tested (hysteresis, cooldown, daily cap)
- [ ] Quitting an app with unsaved changes shows its own save dialog (graceful)
- [ ] Launch at login verified on an ad-hoc-signed bundled build (`bun tauri build`)

## M5 — Storage insights → v0.3.0

Specs:
- `SPEC-0018` Category scanner (rules in [storage scanning](architecture/storage-scanning.md))
- `SPEC-0019` Full Disk Access flow and "places I can't see"
- `SPEC-0020` Storage section v2 (categories, Show in Finder)

Covers: FR-17, FR-33, FR-40…FR-42.

Exit criteria:
- [ ] Full scan of a typical home folder completes in background without noticeable
      impact; results cached
- [ ] No TCC prompt appears unless the user opts in
- [ ] Accuracy checklist (NFR-3) repeated, including category sizes vs Finder
- [ ] Verified on an ad-hoc-signed bundled build; until M6, Full Disk Access must
      be granted again after each update (documented in release notes)

## M6 — Signed release → **v1.0.0**

Specs:
- `SPEC-0021` Signing, notarization and release workflow (aarch64 DMG,
  `latest.json`, version-sync check, tag-driven)
- `SPEC-0022` In-app updater
- `SPEC-0023` Homebrew cask, README screenshots, landing section

Covers: FR-65, NFR-9.

Prerequisite (owner decision): Apple Developer Program membership.

Exit criteria:
- [ ] Downloaded DMG opens without Gatekeeper warnings on a clean Mac
- [ ] Full Disk Access survives an update
- [ ] Installing with Homebrew works (own tap first, e.g.
      `brew install --cask guilhermeeng99/tap/breathbar`; see Q4)

## Later (P2 backlog)

- Rich hover card (FR-6), 30-min verdict sparkline
- Notification action buttons via `UNUserNotificationCenter` bridge (FR-52)
- Safe cleanups to Trash (FR-34)
- GPU utilization, battery health, Intel support, user-tunable thresholds
- Global shortcut to open the panel

## Open questions

| # | Question | Needed by |
| --- | --- | --- |
| Q1 | Will we get an Apple Developer Program membership (US$ 99/yr)? | M6 |
| Q2 | App icon and menu bar glyph design (who draws them?) | M1 |
| Q3 | Bundle identifier: `io.github.guilhermeeng99.breathbar` or a custom domain? | M0 |
| Q4 | Homebrew: own tap first or official `homebrew-cask`? (official cask has popularity requirements) | M6 |
| Q5 | Bring a basic "what is using my disk" view (folders that need no privacy prompt: caches, Xcode, simulators, Docker, package caches) forward to M3, and move launch at login + storage notifications to M3? | M3 |
| Q6 | Is the native tooltip enough for "hover = summary", or should the rich hover card (FR-6) move up? Decide at M1 exit | M1 |
| Q7 | Add a short-window storage rule (e.g. available dropped > 10 GB in 60 min) to catch sudden fills like Docker pulls or Xcode builds? | M2 |
| Q8 | Should Developer ID signing (Q1) arrive by M5, so the Full Disk Access flow can be verified properly? | M5 |
