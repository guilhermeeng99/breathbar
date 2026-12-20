# 2026-12-20 — Owner's Mac check of the signed release build

**Context:** M4/M6, [SPEC-0024](../specs/SPEC-0024-self-signed-identity.md)
AC-10 and step 4 of the owner checklist ("Checks on your Mac"). The owner
built the release bundle with `scripts/sign-local.sh`, copied it to
`/Applications` and opened it on his Mac (macOS 27, English system locale,
Normal text size). The agent did not launch or touch that copy, ran no scan on
the real home and caused no permission prompt; it recorded the results and
fixed the two UI defects the run found.

## Steps
1. Owner: signed release bundle, CDHash
   `e0db85387a916392e366f745f120d59ea6a81012`, DR `identifier
   "io.github.guilhermeeng99.breathbar" and certificate root =
   H"837aebe81bc46485be5924fcbf434da4593345fa"`, copied to `/Applications`
   and opened. No Gatekeeper prompt: a local copy has no quarantine
   attribute (only `com.apple.provenance`). "Open Anyway" is still checked by
   SPEC-0023 O-2 with a downloaded DMG.
2. Owner: log `Breathbar 0.0.0 started`, `sampler: started`, `onboarding:
   shown (first launch)`, `privacy: fda=Denied`, process snapshots refreshed.
   Tray icon in the menu bar; the panel opened ("All good", top apps by memory
   and processor, storage 25 GB free of 494 GB).
3. Owner: a user-requested scan took 26.5 s (CPU 15.0 s): 7 categories,
   4 blocked, 0 TCC `AUTHREQ_PROMPTING` lines. Xcode 35 GB, developer tool
   downloads 23 GB, temporary app files at least 17 GB, "Places I can't see
   (5)".
4. Owner: Settings opened from the panel; display modes A/B/C applied live;
   mode D hid the item behind the notch/overflow, as the notch note warns.
   91–112 MB RSS, 0.0 % CPU idle. The updater checked GitHub after onboarding
   and got `NotFound` (no release published yet, expected).
5. Agent: SPEC-0024 AC-10 recorded as Pass; SPEC-0024 is Done. Owner
   checklist: AC-10 ticked; "Start here" step 4 notes what this run covered.
   No other box ticked, because none of their exact steps was followed:
   SPEC-0002 tray/panel basics, SPEC-0016 onboarding shown once and done,
   SPEC-0020 a scan on the real home, SPEC-0017 modes (mode D hid the item
   behind the notch/overflow).
6. Agent: fixed the two defects below, each with regression tests; measured
   the onboarding window in the dev preview (`?window=onboarding`, mocked IPC)
   at 480 pt in en and pt-BR at every text size, in the Browser pane
   (Chromium) and in an offscreen `WKWebView` (same numbers).
7. Checks: `bun install --frozen-lockfile`, typecheck, test, build;
   `cargo fmt --check`, clippy `-D warnings`, `cargo test --locked`;
   `src-tauri/target` removed.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Onboarding ("Welcome to Breathbar", 480 × 610 pt): the bottom ~10 pt of "Get started" cut off, no bottom padding | The height had 13 pt over the preview's 597 pt, and the button was the last item of the scrolling content. The real window needed ~39 pt more (610 + 10 cut + 16 padding), so the button went under the edge; the overlay scrollbar gave no hint. The preview, in Chromium and in WKWebView, still measures 597 pt, so the source of the extra height was not reproduced outside the app | "Get started" moved to a footer outside the scroll container (flex column; content `min-height: 0` scrolls, footer `flex: none` with 1rem bottom padding). Heights re-measured with the footer: 613 / 731 / 940 pt (max of en and pt-BR) → `height_for` 665 / 780 / 990 (+48 pt). Tests: Rust `heights_leave_a_margin_above_the_measured_content`, Vitest footer tests in both locales (SPEC-0016 §8) |
| Storage, first scan: "Checking folders…" shown twice (list note and "Checking folders… · Check now") | SPEC-0020 §3.3's `running` row put `storage.scan.running` in both the list and the scan line; with no result both rendered. The disabled button was muted like the text around it, so it read as an action | No result: the list says it, the scan line has no lead. With a result: rows plus the scan line's text. While running the `aria-disabled` button stays focusable but is visually hidden unless keyboard-focused; no ` · `. The `sr-only` announcement is unchanged (once). Tests in both locales (SPEC-0020 §8) |
| Is AC-10's "`sampler: sample`" in the log? | That line is debug-level; the owner reported `sampler: started` and the process refreshes | Accepted with the panel's live verdict and per-app numbers as evidence that sampling and footprints work under the hardened runtime (SPEC-0024 §7) |

## Next
- Owner: on the next signed build, re-check the onboarding window at every
  text size in both languages (SPEC-0016 AC-19) and the scan line during a
  first scan (owner checklist, SPEC-0020 section).
- Owner: the remaining per-spec boxes under "Checks on your Mac".
