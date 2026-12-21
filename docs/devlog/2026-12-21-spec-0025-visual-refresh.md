# 2026-12-21 — SPEC-0025: visual refresh

**Context:** the owner asked for Pacebar's look (cards, big numbers, little
text). [SPEC-0025](../specs/SPEC-0025-visual-refresh.md). The tokens and the
shared controls came first; then the verdict, top apps, storage, footer,
Settings and onboarding were restyled in parallel, one area per agent, each
followed by a reviewer.

## Steps
1. Tokens: `--bb-card` is now the darker window; sections sit on
   `--bb-surface`. New pairs in `tokens.test.ts`. Light borders moved to
   `#7c7c80` and more-contrast light got a white window to keep 3:1 / 7:1.
2. Shared controls in `src/styles/controls.css` (`bb-switch`,
   `bb-segmented`, `bb-rows`/`bb-row`), the `icon` button variant.
3. Settings is a sidebar with pages; the window is 720/820/920 × 520/580/640
   pt instead of one tall column.

4. Owner review in `bun tauri dev`: the verdict card and the "Why" list
   were removed from view (kept visually hidden for VoiceOver), and top apps
   became two cards, Memory and Processor. The suggestion button,
   `suggestionFor`, `defaultDimension`, the switch and the storage focus
   request went with them.

5. Owner review: the Storage card now matches Memory and Processor. One list
   in the app rows' classes (`apps-list`, `apps-row`): the 5 largest sized
   categories, "Show in Finder" as an icon button in the chevron column, then
   a muted "Others" (`AggregateRow`) = header used − rows, clamped at 0, so the
   list adds up to the header. The disk bar (`storage-bar.tsx`), forecast,
   real-free note, Details, the inner heading and "Show all" were removed with
   their CSS, tests and catalog keys, plus the unused `--bb-storage-*` tokens
   and the Time Machine copy-count text (count-only rows now fall into Others).

## Problems
- **Symptom:** the AC-13 "no hard-coded user text" test flagged "38 GB".
  **Cause:** the storage headline now shows the formatted size on its own,
  without a catalog sentence around it. **Solution:** the test allows a bare
  formatted size (it comes from `format.ts`, not from copy).
- **Symptom:** the segmented controls in Settings and onboarding were 4 px
  under the hit target. **Cause:** the shared option used
  `calc(var(--bb-hit) - 4px)`. **Solution:** `var(--bb-hit)`; the switch
  gets a `::before` overlay that grows its hit area to `--bb-hit`.
- **Symptom:** `sampler::cpu::tests::no_leak` failed once in the full
  `cargo test` run and passed alone. Not touched here; it is sensitive to load.

- **Symptom:** after a panel hide, an app only in the Processor card lost its
  "still running" line and Force quit. **Cause:** with no local quit entry the
  origin defaulted to `memory`. **Solution:** with no local entry, Memory owns
  the app when it is in its top 5, else Processor; regression tests in
  `quit-controls.test.tsx`.

## Notes
- Older specs (SPEC-0010, 0012, 0015, 0016, 0020) still quote copy that
  SPEC-0025 shortened; the catalogs are the source of truth for the words.
