# SPEC-0025: Visual refresh (cards, less text)

| Field | Value |
| --- | --- |
| Status | In progress (owner check pending: AC-6); shipped in v1.0.0 |
| Milestone | Post-M6 polish |
| Requirements | FR-12, FR-13, FR-14, FR-16 (changed by owner decision, §3.2); FR-15, FR-17, FR-18 (look and copy only); FR-60…FR-65 (Settings layout), NFR-5 (unchanged), NFR-6 |
| Related ADRs | — |
| Depends on | SPEC-0009 (tokens, primitives), SPEC-0013 (Settings window), SPEC-0016 (onboarding) |
| Supersedes | The visible verdict card, reasons list and suggestion button of [SPEC-0010](SPEC-0010-verdict-and-reasons.md) (parts of AC-17, AC-18) and [SPEC-0014](SPEC-0014-quit-and-force-quit.md) (part of AC-19); the switch of [SPEC-0011](SPEC-0011-top-apps.md) (parts of AC-20, AC-21); the bar, headline, chip, forecast line, Detalhes and manage button of [SPEC-0012](SPEC-0012-storage-summary.md) (AC-12, AC-20, parts of AC-15, AC-16, AC-19); the sentences, "Mostrar todas" and Detalhes of [SPEC-0020](SPEC-0020-storage-section-v2.md) (parts of AC-14, AC-15); the one-column Settings of [SPEC-0013](SPEC-0013-settings-window.md) (part of AC-22) |
| Branch / PR | `design/pacebar-refresh` / #54 |
| Created / Done | 2026-12-21 / — (merged 2026-12-21; AC-6 with the owner) |

## 1. Summary

The owner asked for the look of [Pacebar](../research/pacebar-analysis.md):
clean, calm, little text. Today every section is a block of text separated by
rules, the footer is two rows of words, and Settings is one long column of
radio buttons. This spec changes the **look and the layout**. By owner decision
it also takes content out of the panel (§3.2): the visible verdict card, the
"Why" list, the suggestion button, the Memory/CPU switch, the disk bar, the
forecast and Details. The rest (data, behaviour, accessibility) stays as each
spec says.

## 2. Scope

**In scope:** tokens, shared controls, the panel's sections and footer, the
Settings window (now a sidebar with pages), the onboarding window, shorter copy.

**Out of scope:** new data, new commands, the tray icon, notifications, new
dependencies.

Copy that this spec shortens supersedes the strings quoted in SPEC-0010,
0012, 0015, 0016 and 0020; `locales/*.json` are the source of truth.

## 3. Design

### 3.1 Principles

- **Cards on a darker window.** The window is `--bb-card`; every section is a
  rounded card (`--bb-surface`, `--bb-radius` 14 px, 1 px `--bb-border`).
  No horizontal rules between sections.
- **Numbers first, words second.** A section's main value is large and bold;
  its context is one muted line (`--bb-muted`, `text-secondary`).
- **Fewer words.** Cut headings and sentences that repeat what a number or a
  control already says. A heading that only frames the obvious stays in the
  accessibility tree (`sr-only`), so regions keep their names (UX §8).
- **Controls, not lists of options.** Two to four short choices are a
  segmented control; on/off is a switch; actions that are well known by their
  icon (settings, quit, Activity Monitor) are icon buttons with a tooltip.
- **Same semantics.** Native radios and checkboxes stay native (visually
  restyled); `h1`, `h2`, `role="meter"`, live regions and Tab order are unchanged.

### 3.2 Panel

- No visible verdict card and no "Why" list (owner decision, 2026-12-21: the
  menu bar icon already shows the level). The verdict stays for VoiceOver
  only: a visually hidden `h1`, the cause sentence with its duration, and the
  polite live region. The suggestion button is gone; quitting stays in the
  app rows, and storage in its own card. **Reversed in part on 2026-12-25**
  (owner decision D2 of [SPEC-0029](SPEC-0029-memory-level.md)): the Memory and
  Processor cards show one reason line while their level is not OK.
- Memory and Processor are two cards (owner decision, 2026-12-21), each with
  its top 5, "Outros apps" and "macOS (sistema)"; no switch. An app in both
  cards shows a quit confirmation only in the card that opened it (quit
  origin `memory` | `cpu`); a Rust-only phase with no local entry belongs to
  Memory when the app is in its top 5, else to Processor.
- Thin rounded bars with no border; values in tabular figures.
- Every card's header shows "used / total" top right, like Pacebar (owner
  decision, 2026-12-21): the used amount large, bold and coloured by level
  (`text-level-ok` / `-strained` / `-critical`; storage Low is strained),
  then a muted " / total". Memory in binary units (Activity Monitor),
  Processor as "23% / 100%", Storage in Finder's units (used = capacity minus
  the shown free number). The visible figure is `aria-hidden`; a hidden
  sentence with spoken units and the level word is read instead
  (`UsageFigure`, `src/components/ui/usage-figure.tsx`).
- Storage: no level chip, no "Manage storage" button (the footer opens the
  pane), no free-space headline and no category descriptions. Laid out like
  Memory and Processor (owner decision, 2026-12-21): the header figure, then
  one list in the app rows' grid with the 5 largest categories that have a
  size (glyph, name, thin bar relative to the largest, size, and "Show in
  Finder" as an icon button in the chevron column), then a muted "Others"
  ("about 204 GB": used minus the rows, so the list adds up to the header;
  count-only Time Machine copies are in it). No disk bar, forecast,
  real-free note, inner heading, "Show all" or Details. Under the list, muted:
  the failed-check note, "Places I can't see", the scan line ("Not checked
  yet." / "Checked 3 h ago" with its button).
- Footer: one row of icon buttons (Activity Monitor, Storage Settings,
  Settings on the left; Quit on the right). Accessible names stay the old
  button texts.

### 3.3 Settings window

A sidebar (`--bb-sidebar`) with the app name and version, then the pages, each
with a coloured icon tile: **General** (text size, language, open at login),
**Menu bar** (display mode, number shown, notch note), **Notifications**,
**Storage**, **Updates**, **About**. The selected page has `--bb-nav-selected`.
Each page: a large title, then groups (an uppercase `bb-group-label` above a
`bb-rows` card); a row is its title and a muted subtitle on the left and its
control on the right. The window is 720/820/920 × 520/580/640 pt (by text
size, clamped to the work area) and no longer needs to fit every group at
once. Up/Down in the sidebar move focus and select the page.

### 3.4 Shared controls (`src/styles/controls.css`)

`bb-switch` (on a native `input[type=checkbox][role=switch]`), `bb-segmented`
and `bb-segmented-option` (a fieldset of labels around visually hidden native
radios), `bb-group-label`, `bb-rows`, `bb-row`, `bb-row-text`, `bb-row-title`,
`bb-row-sub` (all in `src/styles/controls.css`), and the `icon` button
variant. Segmented options and switches keep a `--bb-hit` hit area. New tokens: `--bb-surface`,
`--bb-sidebar`, `--bb-nav-selected`, `--bb-segment`, `--bb-switch-off`,
`--bb-knob`, `--bb-radius`; their contrast pairs are in `tokens.test.ts`.

## 4. Acceptance criteria

- [x] AC-1: Every new token pair passes `tokens.test.ts` in the four modes.
- [x] AC-2: The panel shows Memory, Processor and Storage as cards, with no
      rule between them and no visible verdict; VoiceOver still reads the verdict
      `h1` and hears its changes.
- [x] AC-3: The footer is one row of icon buttons whose accessible names are
      the previous button texts.
- [x] AC-4: Settings opens on **General**; the sidebar reaches every page by
      click and by keyboard; every control of SPEC-0013/0015/0016/0019/0022 is on
      exactly one page.
- [x] AC-5: All checks in `AGENTS.md` pass.
- [ ] AC-6 (**owner**): The panel and Settings look right on the owner's Mac in
      light and dark.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `src/styles/tokens.test.ts` | yes |
| AC-2 | `panel-app.test.tsx`, `verdict-card.test.tsx`, `top-apps-section.test.tsx`, `usage-header.test.tsx`, `category-list.test.tsx`; real VoiceOver is SPEC-0010 AC-17, AC-18 (owner) | yes, except VoiceOver |
| AC-3 | `footer-update.test.tsx` | yes |
| AC-4 | `settings-app.test.tsx` | yes |
| AC-5 | the commands; CI | yes |
| AC-6 | [owner checklist](../owner-checklist.md), SPEC-0025 section | no |

## 6. Risks and open questions

- The panel no longer says **why** in visible words. The reason stays in the
  tooltip and in the spoken sentence. This follows the owner's decision of
  2026-12-21: the menu bar icon already shows the level (§3.2). In use it was a
  problem: a red "10 GB / 16 GB" with no reason. SPEC-0029 brings one line back.

## 7. Verification

Recorded as passing by the agent on 2026-12-21. The tests behind each line were
found by reading them on 2026-12-24, not run again.

| AC | Result |
| --- | --- |
| AC-1 | Pass: `tokens.test.ts` checks the pairs on `--bb-surface`, `--bb-sidebar`, `--bb-nav-selected`, `--bb-segment` and the icon tiles in light, dark and both more-contrast modes |
| AC-2 | Pass: "two cards (SPEC-0025 §3.2)" (`top-apps-section.test.tsx`); hidden `h1`, sentence and polite live region (`verdict-card.test.tsx`). `panel.css` draws each section as a card and has no rule between them. VoiceOver itself: owner, with SPEC-0010 |
| AC-3 | Pass: "is one row of icon buttons in Tab order, Quit last (SPEC-0025 §3.2)" |
| AC-4 | Pass: "SettingsApp sidebar and pages (SPEC-0025 AC-4)": six pages in order, opens on General, each control on exactly one page, Up/Down |
| AC-5 | Pass: Frontend, Rust and App build green on #54 |
| AC-6 | Owner. The owner reviewed the result in `bun tauri dev` on 2026-12-21 ([devlog](../devlog/2026-12-21-spec-0025-visual-refresh.md)); a look in both light and dark is not recorded |

## 8. Implementation log

- 2026-12-21: tokens and shared controls; sections, Settings and onboarding
  restyled ([devlog](../devlog/2026-12-21-spec-0025-visual-refresh.md)).
  AC-1…AC-5 pass (agent); AC-6 is the owner's.
- 2026-12-21: shipped in v1.0.0. The onboarding window it restyled was removed
  the same day ([SPEC-0026](SPEC-0026-remove-onboarding.md)).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-21 | Created and implemented; status In progress (AC-6 owner check pending) | Owner request: the look of Pacebar |
| 2026-12-24 | ACs got checkboxes; Test plan, Risks, Verification and this section added; Summary and Requirements no longer say "look only"; "Supersedes" lists what the panel lost. No design change. Until 2026-12-21 the number SPEC-0025 was reserved for a conditional notification fallback (SPEC-0015 §6), now a future spec with no number | Post-release audit: the spec had no record of how each AC was checked |
| 2026-12-25 | §3.2 and §6: one visible reason line is back in the Memory and Processor cards while they are not OK ([SPEC-0029](SPEC-0029-memory-level.md) §3.3) | Owner decision D2 |
