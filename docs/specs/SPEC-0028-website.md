# SPEC-0028: Website and short README

| Field | Value |
| --- | --- |
| Status | Done |
| Milestone | Post-M6 polish |
| Requirements | NFR-5 (shape + colour), ADR-0005 (no telemetry) |
| Related ADRs | ADR-0005, ADR-0011 |
| Depends on | SPEC-0025 (panel), SPEC-0027 (icon), SPEC-0023 (install guide) |
| Branch / PR | `spec/0028-website` / #61 |
| Created / Done | 2026-12-22 / 2026-12-22 |

## 1. Summary

> Since 2026-12-26 the page speaks to people with a Mac, Windows or Linux, and its part
> "Install" has a block for each: [SPEC-0036](SPEC-0036-three-systems-in-public.md).
>
> [SPEC-0037](SPEC-0037-website-story.md) (draft, not published) puts a story before the live
> demo. It changes the opening, §3.4 (the icon in the header) and §3.5 (what moves).

A one-page site at <https://guilhermeeng99.github.io/breathbar/>, in English, that
shows what Breathbar does by letting people use it: the
app's own panel runs in the page with made-up data. The README becomes short and
links to it; the long install guide moves to `docs/install.md`.

## 2. Scope

**In scope:** `site/`, its build, tests and deploy; pictures made from the demo;
the README rewrite and `scripts/check-readme.sh`.

**Out of scope:** any change to the app; a custom domain; analytics; a blog or
docs site; a download button (macOS 27 trashes the app, SPEC-0023 §3.11).

## 3. Design

### 3.1 Files

| Path | Role |
| --- | --- |
| `site/index.html` | The page, with `{{key}}` holes |
| `site/copy.json` | All copy. Keys ending in `Html` are trusted markup, the rest is escaped |
| `site/build/` | `render.ts` (pure) and `pages.ts` (Vite plugin) |
| `site/src/` | Page script and plain CSS |
| `site/src/demo/`, `site/demo/index.html` | The panel in a frame, with made-up data |
| `site/shots/` | Dev-only page and script for the pictures (§3.6) |

`bun run site:dev` (port 1430), `bun run site:build` (→ `site/dist`). No new
dependency: same Vite, React and Tailwind as the app. The app's own build and CSS
never read `site/` (`@source not`, `optimizeDeps.entries`).

### 3.2 Page

The plugin fills `index.html` from `copy.json` at build time: the text is in the HTML, readable
without JavaScript and by search engines. An unknown key fails the build. The menu
bar glyphs are inlined from `src-tauri/icons/source/tray/`, so the site cannot
drift from the app.

### 3.3 The demo

- `site/demo/index.html` renders the app's `Root` (label `main`) with its Tauri IPC
  mocked. It lives in an `iframe` because the panel's CSS resets the document.
- Three scenes: all good, under strain (memory, Google Chrome), critical (disk).
  Numbers add up and levels follow the health model (tests).
- Quitting an app works, sped up: 0.9 s instead of the real wait, and the level
  clears at once instead of after 3 minutes. The page says so.
- "Check again" in Storage plays a short scan. `player.ts` runs all of this; a new
  scene cancels it.
- Buttons that open another window or Finder do nothing, and the page says so.
- App icons are coloured initials, not third-party logos.
- The page and the frame talk through `postMessage`, same origin only.

### 3.4 Page behaviour

The level chosen changes the panel, the hover text (the app's own strings), the
glyph in the header, and the colour and speed of the breath (with SPEC-0037 the breath belongs
to the story, and the demo changes only the first three). Copy button with a
fallback that selects the line. Without JavaScript the demo becomes a picture and
everything else stays.

### 3.5 Look

System fonts; the app's green, with amber and red only for levels; light and dark
from the system. The header is a macOS menu bar whose Breathbar icon sits over the
panel's arrow. One animation, the breath, off with `prefers-reduced-motion`. With SPEC-0037
the motion is the story, driven by the scroll; the three halos of the breath and the blur
behind the header are gone.

### 3.6 Pictures

`site/shots/render.sh` renders, with headless Chrome, the link preview and the
no-JavaScript panel (`site/public/`) and the README hero in light and dark
(`docs/images/readme/`). The panel is real and the data is made up, and the README
says so. This replaces the owner's screenshots (SPEC-0023 §3.6, O-2).

### 3.7 Publishing

`.github/workflows/site.yml` builds and deploys to GitHub Pages on pushes to
`main` that touch the site or the app's UI. Actions are pinned by SHA; only the
deploy job gets `pages: write` and `id-token: write`. Pull requests build the site
in CI's Frontend job.

### 3.8 README

Short README: icon, one sentence, picture, install, what you get, principles.
Details (messages table, manual install, updates, verify, uninstall) are in
`docs/install.md`. The six README anchors stay, since
the v1.0.0 release notes link to them. `scripts/check-readme.sh` checks the
README and the guide.

Public material is English only (owner decision, 2026-12-22): no Portuguese README,
guide, page or release-note lines. The app keeps both languages (NFR-6).

## 4. Acceptance criteria

- [x] AC-1: `bun run site:build` produces the page; CI runs it.
- [x] AC-2: Every string is used and the page is in English only.
- [x] AC-3: In every scene the numbers add up and the storage level matches the
      health model.
- [x] AC-4: Quitting Google Chrome in "Under strain" leads to "All good".
- [x] AC-5: The page works at 375 px and 1366 px, light and dark, by keyboard and
      with no console error; no horizontal scroll.
- [x] AC-6: The page loads nothing from another site.
- [x] AC-7: `check-readme.sh` and `check-install-script.sh` pass and still fail on a
      broken picture, a broken guide anchor and a missing `codesign --verify`.
- [x] AC-8: The published site answers.

## 5. Verification

| AC | How |
| --- | --- |
| AC-1 | CI "Frontend" |
| AC-2, AC-6 | `site/build/render.test.ts` |
| AC-3, AC-4 | `site/src/demo/scenes.test.ts`, `player.test.ts` |
| AC-5 | Browser check, results in §6 |
| AC-7 | Scripts plus three broken copies |
| AC-8 | Browser check after the merge |

## 6. Implementation log

- 2026-12-22: the owner approved the direction (site with a live demo, icon from the
  menu bar circle, pictures with made-up data, short README) and asked the agent to
  carry all of it through.
- Independent review (4 angles, each finding checked by a second reviewer): 15
  confirmed findings, listed in the
  [devlog](../devlog/2026-12-22-spec-0028-website.md). All fixed here except one in
  the app: it calls the macOS "Lixo" "Lixeira" in Portuguese (follow-up).
- AC-5, 2026-12-22, built-in browser with phone emulation: 320, 375 and 768 px,
  page width = screen width; 1366 px light, 1440 px dark. Not tested on a real iPhone.
- 2026-12-22: the owner saw the preview and asked for English only. The Portuguese
  page, README, guide and pictures, already built, were removed.
- 2026-12-22, AC-8: published by `site.yml` after #61; page, demo, pictures and the
  quit flow checked on the public address, no console error, one host only.
- 2026-12-24, post-release audit: the demo gave VoiceOver "Memory, processor and disk
  have room to spare" in "Under strain" and "Critical"; each scene now carries the
  reason the app would send. The hover text no longer adds "Click for details" when all
  is good, like the app.
- 2026-12-24 (found by the post-release audit): the published v1.0.0 notes also
  link to `README.pt-BR.md` on `main` (`#install`, `#manual-install`). §3.8 kept
  only the `README.md` anchors, so those two links open a 404 page since the
  Portuguese README was removed. A published release is not edited by the agent:
  the fix is the owner's (owner checklist, O-10). The v1.0.1 notes are fine.

## 7. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-22 | Created and implemented; status Done | Owner request: a website and a short README |
| 2026-12-24 | PR number, the note on the v1.0.0 links (§6) and this section added. No separate Test plan or Risks section: §5 says how each AC was checked | Post-release audit |
| 2026-12-25 | Pictures rendered again from a taller frame (932 px): the "Under strain" scene has the reason line of [SPEC-0029](SPEC-0029-memory-level.md). Every scene carries the new `usage` fields | The panel changed |
| 2026-12-26 | Note in §1: texts, "Install" and pictures for three systems | [SPEC-0036](SPEC-0036-three-systems-in-public.md) |
| 2026-12-28 | Notes in §1, §3.4 and §3.5: the opening becomes a story, and the comparison section is part of it | [SPEC-0037](SPEC-0037-website-story.md) |
