# SPEC-0027: App icon and final menu bar glyphs

| Field | Value |
| --- | --- |
| Status | Done |
| Milestone | Post-M6 polish |
| Requirements | FR-2, NFR-5 (glyphs, unchanged) |
| Related ADRs | — |
| Depends on | SPEC-0001 §3.7 (icon files), SPEC-0006 §3.8 (glyph set) |
| Branch / PR | `spec/0027-app-icon` / #60 |
| Created / Done | 2026-12-22 / 2026-12-22 |

## 1. Summary

The app icon was a placeholder "B" since M0 (question Q2). It becomes the menu
bar's own "All good" glyph, a ring with a breath wave, on the accent green. The
six menu bar glyphs stay as they are and are no longer placeholders: they are the
base of the icon. Closes Q2.

## 2. Scope

**In scope:** `src-tauri/icons/source/app-icon.svg` and the five bundle files made
from it; the "placeholder" wording in the glyph sources and the docs.

**Out of scope:** any change to the glyph shapes or colours; a release (the icon
ships with the next version); the website (SPEC-0028).

## 3. Design

- **Shape.** Ring (radius 250, stroke 56) and one full breath wave with the
  proportions of `tray-template.svg`, white. Breathbar has no Dock icon, so
  people meet the glyph in the menu bar first; the same shape in Finder,
  notifications and Settings makes it one thing.
- **Body.** 824 px rounded square (radius 186) inside 1024, Apple's macOS grid; a
  vertical gradient `#43a287` → `#1d5143` around the accent `#2f6f5e`.
- **Breath.** Two soft halos outside the ring. They fade out at 16–32 px, where
  only the ring and the wave have to read.
- **Rejected:** a ring half filled with a wave (reads as a water tracker, and a
  half-filled ring already means "Under strain"); concentric discs (no link to the
  menu bar); a light body (weak on light backgrounds).
- **Generation.** `bun tauri icon src-tauri/icons/source/app-icon.svg -o <tmpdir>`,
  then copy only the five files of `bundle.icon` (SPEC-0001 §3.7).

## 4. Acceptance criteria

- [x] AC-1: The five `bundle.icon` files are generated from the new SVG; the SVG has
      no `<text>`.
- [x] AC-2: The ring and the wave are recognisable at 32 px on a light and on a dark
      background.
- [x] AC-3: The glyph PNGs are byte-identical; `cargo test` (SPEC-0006 AC-9) passes.
- [x] AC-4: No doc or source still calls the icon or the glyphs placeholders, except
      history (devlog, implementation logs of done specs).

## 5. Verification

| AC | Result |
| --- | --- |
| AC-1 | Pass: generated 2026-12-22, five files replaced |
| AC-2 | Pass: comparison sheet at 170/64/32/16 px on `#e9edf2` and `#24262b` |
| AC-3 | Pass: `git diff --stat` lists no `icons/tray/*.png`; CI "Rust" |
| AC-4 | Pass: `grep -rni placeholder` |

## 6. Implementation log

- The owner approved the direction ("start from the circle already used in the menu
  bar") on 2026-12-22 and asked the agent to carry it through.
- The icon reached users with v1.0.1 (2026-12-22).

## 7. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-22 | Created and implemented; status Done | Owner decision on Q2 |
| 2026-12-24 | PR number and this section added. No separate Test plan or Risks section: §5 says how each AC was checked, and no risk was recorded | Post-release audit |
