# Requirements sweep for v1.0 (O-7)

Owner checklist item **O-7** ([owner checklist](../owner-checklist.md#m6--first-public-release)),
roadmap **M6 exit criterion 4**. The agent prepared this table on 2026-12-20
from `main` at `6a6995c` and updated it on 2026-12-21 (`main` at `5052245` plus
the O-7 agent follow-up and the owner's decisions below, and the SPEC-0011
agent checks and the SPEC-0003 AC-10 re-check on `f4b22fd`). **The owner signs it
off** (the O-7 box stays open until then).

**Updated on 2026-12-24, after v1.0.1.** v1.0.0 was published on 2026-12-21
without this sign-off ([release exception](../roadmap.md#release-exception-v100)),
so the table no longer guards a release: it lists what the owner still has to
check. What changed in this update:
- SPEC-0025 and SPEC-0026 (2026-12-21) removed parts of the UI. FR-13 left the
  P0/P1 list, as FR-64 did; FR-12, FR-14 and FR-16 were checked again against the
  UI that ships. ACs for removed UI are dropped, not passed, and are out of the
  lists below.
- SPEC-0025 to SPEC-0028 are in the status table; in the requirement tables,
  SPEC-0025 is named only in the rows whose UI it changed. The counts are new.
- "Before publishing" and "pre-publish" below keep the names of the O-7 rule.

**O-7 sign-off rule (owner decision, 2026-12-21):** every P0/P1 row of
[requirements.md](../product/requirements.md) maps to a spec whose
**pre-publish** ACs pass. ACs that can only pass after v1.0.0 is published are
marked **After publishing (do not block O-7)** (⏭ in the tables) and are
tracked under O-4, O-9 and O-5b (and the optional O-8), not by this sweep.

How it was made:
- Every P0/P1 row of `requirements.md` was matched to the specs whose header
  "Requirements" line names it as implemented (not only "supports"). In a
  header, "supports" covers every item after it on that line; "inputs to" /
  "data for" mark a spec that feeds another spec's UI. Those specs are shown
  in the same column after "supports:" or "data:" and do not decide the
  verdict. "—" in Proving ACs means the spec claims the requirement in its
  header but has no AC dedicated to it.
- Each spec's status is copied from its header table as it stands today.
- Each AC listed was read in the spec's §4 (checkbox) and §7 (verification
  record): ✓ = ticked and recorded as passed, ☐ = open, ⏭ = open and
  **after publishing** (does not block O-7).
- NFR rows have no priority column in `requirements.md`; they are all treated
  as required for v1.0 ("P0/P1 together are the first usable version").

Verdicts:
- **Covered**: every spec that implements the requirement is Done.
- **Covered — owner checks pending**: the requirement is implemented and its
  automated or agent ACs pass; a spec is still "In progress" because of
  pre-publish owner checks (listed). A † marks rows where an *agent* check is
  also still open (see [Agent checks still open](#agent-checks-still-open-not-in-the-owner-checklist)).
- **Covered — after publishing only**: every pre-publish AC of the
  implementing specs passes; the only open ACs are ⏭ (O-3/O-4/O-9/O-5b). This
  verdict satisfies O-7.
- **Gap**: no spec, or the spec does not cover the requirement.

## Summary

| Verdict | P0/P1 rows |
| --- | --- |
| Covered | 1 (FR-43) |
| Covered — owner checks pending | 41 (1 of them also has an open agent check, †) |
| Covered — after publishing only | 1 (FR-65) |
| Gap | **0** |
| Total | 43 (32 FR rows, FR-3 split into its P0 and P1 parts; 11 NFR) |

On 2026-12-21 the total was 45, with FR-13 and FR-64 (removed by owner decision).

Changes since 2026-12-20: NFR-8 moved from Covered to "owner checks pending"
(SPEC-0001 was reopened: AC-6/AC-7 were never ticked); FR-65 moved to
"after publishing only" (SPEC-0022 AC-12, AC-13, AC-15 and SPEC-0021 AC-12
pass; what is left is SPEC-0021 AC-13 and SPEC-0022 AC-16, both ⏭); † rows
went from 8 to 4 (the O-7 agent follow-up closed or handed to the owner every
agent check but three), then to 1 on 2026-12-21 (SPEC-0011 AC-13 and AC-15's
agent part pass on a debug bundle; only SPEC-0003 AC-10's agent part is left,
table below).

**No P0/P1 requirement lacks an implementing spec.** What stands between
today and O-7 is verification, not implementation: 24 of 28 specs are "In
progress". Three of them (SPEC-0021, SPEC-0022, SPEC-0023) are open only for ⏭
ACs; the others for pre-publish owner checks (plus one agent re-check, below).
Done: SPEC-0008, SPEC-0024, SPEC-0027, SPEC-0028.

The four "decision needed" items of 2026-12-20 are settled (see
[Decisions taken](#decisions-taken-2026-12-21)): post-publish ACs no longer
block O-7, SPEC-0021 AC-12 was reworded to the terminal-installer path and
passes, the agent checks were run, and the status headers were fixed.

### Owner checks that block O-7 (pre-publish)

Merged across specs (one session can tick several boxes) and grouped by
what you do. Exact steps: [owner checklist](../owner-checklist.md), section
of each spec.

1. **One Web Inspector session** (debug bundle, panel,
   Settings): SPEC-0001 AC-6, AC-7 · SPEC-0002 AC-19 · SPEC-0009 AC-25 ·
   SPEC-0015 AC-19.
2. **One VoiceOver session**: SPEC-0002 AC-13 · SPEC-0006 AC-18 · SPEC-0009
   AC-26 · SPEC-0010 AC-17, AC-18 (announcements) · SPEC-0011 AC-20 ·
   SPEC-0012 AC-19 · SPEC-0013 AC-24 · SPEC-0014 AC-18 · SPEC-0017 AC-12
   (label in A–D) · SPEC-0020 AC-15.
3. **One appearance session** (light, dark, tinted / Liquid Glass bar,
   Increase contrast, Reduce motion): SPEC-0002 AC-2 · SPEC-0006 AC-17 (and
   AC-13's glyph screenshots) · SPEC-0009 AC-27 · SPEC-0025 AC-6 · SPEC-0011
   AC-21 · SPEC-0014 AC-19 · SPEC-0017 AC-12 (colours; covers AC-9's on-screen
   part and redraw on switch).
4. **Panel and window behaviour**: SPEC-0002 AC-6 (Finder, Spotlight), AC-8
   (second desktop), AC-11 (hidden icon), AC-9 (external display, may be
   recorded as not verified) · SPEC-0004 AC-6 (cadence after closing) ·
   SPEC-0009 AC-20 (two-finger scroll in a capped panel; the agent half
   passed) · SPEC-0011 AC-11 (truncated-name tooltip) · SPEC-0012 AC-15
   (footer links from the icon), AC-16 (keyboard and Esc on the bundle; passes
   in the dev preview) · SPEC-0013 AC-12…AC-22, AC-25 (M3 release-bundle
   checkpoint) · SPEC-0016 AC-16, AC-19 (Settings) · SPEC-0026 AC-6 (first
   launch) · SPEC-0017 AC-9 (on screen, redraw on switch), AC-10 (click on the
   number; Settings fits with C chosen), AC-12 (notch, wording) · SPEC-0020
   AC-14 (keyboard).
5. **Accuracy, NFR-3** (Activity Monitor and Finder side by side): SPEC-0004
   AC-5 · SPEC-0005 AC-8 · SPEC-0006 AC-14, AC-15, AC-16 · SPEC-0011 AC-15 ·
   SPEC-0018 AC-14 (with Full Disk Access) · SPEC-0020 AC-13a, AC-13b.
6. **System events**: SPEC-0004 AC-8 (App Nap column), AC-9 (sleep/wake),
   AC-10 (Low Power Mode).
7. **Health engine and long-run memory (release bundle)**: SPEC-0007 AC-24
   (real workload) **or** accept the D13 disk-low substitution; AC-23 is
   optional (run or skip with a reason) · SPEC-0005 AC-13 (30 min at the
   forced 5 s cadence on the release app) **or** accept the agent's debug-bundle
   run (24 → 25 MiB, growth 1 MiB < 5 MB) and amend the AC.
8. **Quit**: SPEC-0014 AC-11…AC-17 (AC-14 needs the signed bundle).
9. **Notifications** (posts real banners): SPEC-0015 AC-13…AC-18, AC-20a
   (optional) / AC-20b. The installed app logged 12 `notify: delivered` lines
   from 2026-12-20 to 2026-12-24; whether banners were seen is not recorded.
10. **Launch at login** (changes real Login Items): SPEC-0016 AC-20, AC-24,
    AC-25, AC-26. The log has a hint for AC-24, not proof (owner checklist).
11. **Privacy and storage on a signed build**: SPEC-0018 AC-13 = SPEC-0019
    AC-13 (one run) · SPEC-0019 AC-14, AC-15, AC-17, AC-20 · SPEC-0020
    AC-12a, AC-12b.
12. **Updater**: done. SPEC-0022 AC-12, AC-13 (`updater-e2e.sh`) and AC-15
    (= O-5, which also answered SPEC-0019 AC-16 = O-6) pass.
13. **Release sequence** (SPEC-0023 §3.9): O-5 ✓, O-6 ✓; SPEC-0021 AC-12 ✓
    (terminal installer on the `v0.1.0-rc.1` draft, 2026-12-20); O-2 (SPEC-0023
    AC-3, AC-10) ✓ through SPEC-0028's rendered pictures; O-3a (SPEC-0023
    AC-17) not met, v1.0.0 was published without it. Left: O-1 (for O-4 and
    O-9) and O-7 (this sweep).
14. **GitHub web UI**: SPEC-0003 AC-10, Insights › Dependency graph ›
    Dependabot lists bun, cargo and github_actions (the API needs a scope the
    agent does not have).

**After publishing (do not block O-7)**, tracked under the release sequence:
O-3 published v1.0.0 on 2026-12-21 (SPEC-0021 AC-13 ⏭ stays open for O-7 and
O-4); O-4 (SPEC-0023 AC-11, AC-12 ⏭); O-9 (SPEC-0023 AC-13 ⏭); O-8 (SPEC-0023
AC-15 owner part ⏭, optional); O-5b (SPEC-0022 AC-16 ⏭: the update ran on
2026-12-22, the owner confirms that no prompt appeared).

Decisions folded into those ACs (answer while doing them): Q6 native tooltip
and D6 memory units (SPEC-0006); copy tone (SPEC-0014 AC-19); colour per
dimension and the mode C label (SPEC-0017 §6); reveal window cap 3 or 1
(SPEC-0020); SPEC-0005 AC-13 release run or amend (item 7).
No longer open: Q2, the glyphs (decided 2026-12-22, SPEC-0027); the two "Gerenciar
armazenamento" buttons, primary vs secondary quit in the verdict, and the Settings
height (gone with SPEC-0025); C/D greyed vs hidden (SPEC-0017 enabled them).

### Agent checks still open (not in the owner checklist)

Verification only; no code is missing. They keep a spec "In progress" next
to the owner checks:

| Spec | AC | What is missing | Affects |
| --- | --- | --- | --- |
| SPEC-0003 | AC-10 (agent part) | Dependabot's first PR passes the three CI checks (`gh pr checks`). None opened yet. Re-checked 2026-12-21 00:52 UTC (read-only `gh`): `gh pr list --author app/dependabot --state all` is empty; the six update runs of 2026-12-20 (09:25Z and 12:21Z; bun, cargo, github_actions) succeeded with no PR, everything up to date or inside the cooldown (bun 8 days, cargo and github-actions 7). Weekly schedule (Monday, time chosen by GitHub): next run 2026-12-21, else 2026-12-28; grouped PRs come once cooldown-filtered versions age out. Re-checked 2026-12-24: still no Dependabot PR. The Insights page half is owner item 14 | NFR-7 |

Closed by the O-7 agent follow-up (2026-12-20/21, no code changes):
- SPEC-0023 AC-5 ✓ (CI on `main`, run 50695919052, `23 passed, 0 failed`).
- Separate run on 2026-12-21 (`main` at `f4b22fd`): SPEC-0011 AC-13 ✓ (debug bundle opened with `open <bundle path>`,
  `BREATHBAR_FAKE_DISK=494:200:200`: **Processador** selected under `yes` × 10
  with `top=CpuBusy`, **Memória** after `Strained → Ok`) and AC-15 agent part ✓
  (top 3 memory rows, 28 expanded processes within ± 10 % of `top -l 1 …
  -stats pid,mem`; the owner part stays in item 5).
- SPEC-0011 AC-18 ✓ (xlarge, contrast ≥ 7.5:1) and AC-19 ✓ (two clean 5-minute
  closed-panel windows; 0.168 % → 0.178 % CPU, 23 → 24 MB).
- SPEC-0009 AC-21 ✓; AC-20 agent half passes (80 % cap, Page Down scroll),
  trackpad half → owner (item 4).
- SPEC-0005 AC-13 passes on a debug bundle → owner release run or amendment
  (item 7).
- SPEC-0012 AC-15, AC-16 pass in the dev preview → bundle clicks and keys are
  owner steps (item 4).
- SPEC-0001 AC-6/AC-7: CSP baked into the debug build and `withGlobalTauri:
  false` checked by `strings`; the Web Inspector part is owner item 1.

## Spec status (headers, 2026-12-24)

| Spec | Milestone | Status in its header |
| --- | --- | --- |
| [SPEC-0001][s01] | M0 | In progress (owner checks pending: AC-6, AC-7, Web Inspector, with SPEC-0002 AC-19; reopened, was Done) |
| [SPEC-0002][s02] | M0 | In progress (implemented; owner checks pending, see §7) |
| [SPEC-0003][s03] | M0 | In progress (AC-10: owner Insights page; agent re-check of Dependabot's first PR; reopened, was Done) |
| [SPEC-0004][s04] | M1 | In progress (owner checks pending) |
| [SPEC-0005][s05] | M1 | In progress (owner checks pending: AC-8; AC-13's release-build run) |
| [SPEC-0006][s06] | M1 | In progress (owner checks pending) |
| [SPEC-0007][s07] | M2 | In progress (owner checks pending: AC-24 or D13 acceptance; AC-23 optional, run or skip with a reason) |
| [SPEC-0008][s08] | M2 | Done |
| [SPEC-0009][s09] | M3 | In progress (owner checks pending: AC-20 trackpad half, AC-25, AC-26, AC-27) |
| [SPEC-0010][s10] | M3 | In progress (owner checks pending: AC-17, AC-18) |
| [SPEC-0011][s11] | M3 | In progress (owner: AC-11 hover, AC-15 owner part, AC-20, AC-21) |
| [SPEC-0012][s12] | M3 | In progress (owner checks pending: AC-15, AC-16, AC-19) |
| [SPEC-0013][s13] | M3 | In progress (owner checks pending) |
| [SPEC-0014][s14] | M4 | In progress (owner checks pending) |
| [SPEC-0015][s15] | M4 | In progress (owner checks pending) |
| [SPEC-0016][s16] | M4 | In progress (owner checks pending; onboarding part superseded by SPEC-0026) |
| [SPEC-0017][s17] | M4 | In progress (owner checks pending) |
| [SPEC-0018][s18] | M5 | In progress (owner checks pending) |
| [SPEC-0019][s19] | M5 | In progress (owner checks pending) |
| [SPEC-0020][s20] | M5 | In progress (owner checks pending) |
| [SPEC-0021][s21] | M6 | In progress (AC-1 to AC-12 pass; only AC-13 ⏭) |
| [SPEC-0022][s22] | M6 | In progress (every pre-publish AC passes; only AC-16 ⏭) |
| [SPEC-0023][s23] | M6 | In progress (⏭ AC-11, AC-12, AC-13, AC-15 owner part; AC-17 not met) |
| [SPEC-0024][s24] | M4 | Done (2026-12-20) |
| [SPEC-0025][s25] | Post-M6 | In progress (owner check pending: AC-6) |
| [SPEC-0026][s26] | Post-M6 | In progress (owner check pending: AC-6; reopened, was Done) |
| [SPEC-0027][s27] | Post-M6 | Done (2026-12-22) |
| [SPEC-0028][s28] | Post-M6 | Done (2026-12-22) |

## P0 and P1 requirements

### Menu bar

| ID | Requirement | Pri | Spec (status) | Proving ACs | Verdict | Open items |
| --- | --- | --- | --- | --- | --- | --- |
| FR-1 | Menu bar–only app; Dock icon only while Settings is open | P0 | [0002][s02], [0013][s13] (In progress) | 0002 AC-1 ✓; 0013 AC-12, AC-13 ☐ | Covered — owner checks pending | 0013 AC-12/13 (0016 AC-17 dropped with the onboarding, SPEC-0026) |
| FR-2 | Icon shape and colour per level; template glyph when OK | P0 | [0006][s06], [0007][s07], [0017][s17] (In progress) | 0006 AC-8, AC-9, AC-23 ✓, AC-17 ☐; 0007 AC-12, AC-22 ✓; 0017 AC-5 ✓; 0002 AC-2 ☐ | Covered — owner checks pending | 0006 AC-17, 0002 AC-2 (Q2 closed: SPEC-0027) |
| FR-3 (A, B) | Display modes A (icon only, default) and B (icon + word when not OK) | P0 | [0006][s06], [0013][s13] (In progress) | 0006 AC-10, AC-13 (log part) ✓; 0013 AC-1, AC-7 ✓, AC-14 ☐ | Covered — owner checks pending | 0013 AC-14 |
| FR-3 (C, D) | Display modes C (icon + one number) and D (compact text) | P1 | [0017][s17] (In progress) | AC-1…AC-8, AC-11 ✓; AC-9, AC-10 (agent parts ✓, on-screen owner parts ☐), AC-12 ☐ | Covered — owner checks pending | 0017 AC-9 (on screen), AC-10 (click), AC-12, §6 decisions |
| FR-4 | Accessibility label with verdict and main reason | P0 | [0006][s06], [0007][s07], [0017][s17] (In progress) | 0006 AC-10 ✓, AC-18 ☐; 0007 AC-16 ✓ (tray strings); 0017 AC-5, AC-11 ✓ | Covered — owner checks pending | 0006 AC-18 (VoiceOver) |
| FR-5 | Native tooltip, ≤ 4 lines: verdict, reason, storage, "click for details" | P0 | [0006][s06], [0007][s07] (In progress); supports: [0008][s08] (Done); data: [0004][s04], [0005][s05] | 0006 AC-10, AC-11 ✓, AC-14, AC-15 (Finder), AC-16 ☐; 0007 AC-16 ✓; 0008 AC-13 ✓ | Covered — owner checks pending | 0006 AC-14/15/16, Q6 |

### Panel

| ID | Requirement | Pri | Spec (status) | Proving ACs | Verdict | Open items |
| --- | --- | --- | --- | --- | --- | --- |
| FR-10 | Click toggles a panel under the icon; closes on click-outside, Esc, icon | P0 | [0002][s02] (In progress) | AC-3, AC-4, AC-5, AC-10, AC-17 ✓ | Covered — owner checks pending | none of its own ACs; 0002 stays open for AC-2/6/8/9/11/13/19 |
| FR-11 | Panel opens over full-screen apps and on every Space | P0 | [0002][s02] (In progress) | AC-7 ✓; AC-8 ☐ | Covered — owner checks pending | 0002 AC-8 (second desktop) |
| FR-12 | Verdict for VoiceOver: word, sentence, "since N min" (not visible: owner decision 2026-12-21, SPEC-0025) | P0 | [0010][s10], [0025][s25] (In progress) | 0010 AC-1…AC-7, AC-9, AC-11, AC-14 ✓; 0025 AC-2 ✓; 0010 AC-17 ☐ | Covered — owner checks pending | 0010 AC-17, AC-18 |
| FR-13 | ~~Why: up to 3 ranked reasons, "temporary" tag, "Nothing heavy" when OK~~ | — | [0025][s25] (In progress) | — | Removed (owner decision 2026-12-21) | — |
| FR-14 | Top apps in two cards, Memory and Processor: "used / total", top 5 + "Other apps" + "macOS (system)" | P0 | [0011][s11], [0025][s25] (In progress); data: [0005][s05] | 0011 AC-1…AC-8, AC-12, AC-17, AC-18 ✓; 0025 AC-2 ✓; 0011 AC-11 ☐ | Covered — owner checks pending | 0011 AC-11 (tooltip), AC-20, AC-21; 0025 AC-6 |
| FR-15 | Expanding an app shows its processes | P1 | [0011][s11] (In progress); data: [0005][s05] | AC-1, AC-3, AC-14 ✓; AC-15 ☐ (agent part ✓) | Covered — owner checks pending | 0011 AC-15 (accuracy: owner part) |
| FR-16 | Storage card: "used / total", largest categories, "Others" (no bar, free line or forecast: owner decision 2026-12-21, SPEC-0025) | P0 | [0012][s12], [0020][s20], [0025][s25] (In progress) | 0012 AC-1, AC-2 ✓; 0025 AC-1, AC-2 ✓; 0012 AC-16 ☐ | Covered — owner checks pending | 0012 AC-16 (keyboard on the bundle; dev preview passes), AC-19; 0025 AC-6 |
| FR-17 | Storage lists top space consumers by category | P1 | [0020][s20], [0025][s25] (In progress); data: [0018][s18]; supports: [0019][s19] | 0020 AC-1, AC-5, AC-7, AC-11 ✓; 0025 AC-2 ✓; 0020 AC-12a, AC-13a, AC-15 ☐ | Covered — owner checks pending | 0020 AC-12a, AC-13a/b, AC-15 |
| FR-18 | Footer: Activity Monitor, Storage settings, settings, quit | P0 | [0009][s09], [0012][s12], [0013][s13] (In progress) | 0009 AC-7 ✓; 0012 AC-7, AC-8 ✓, AC-15 ☐; 0013 AC-9 ✓; 0002 AC-12 ✓ | Covered — owner checks pending | 0012 AC-15 (footer links from the icon: owner); 0013 owner set |
| FR-19 | Height adapts up to 80 % of the screen, then scrolls | P0 | [0009][s09] (In progress) | AC-8, AC-9, AC-21 ✓; AC-20 ☐ (agent half ✓) | Covered — owner checks pending | owner 0009 AC-20 (trackpad) |
| FR-20 | Live refresh every 2 s while open | P0 | [0009][s09], [0010][s10], [0011][s11] (In progress); supports: [0012][s12], [0020][s20]; cadence [0004][s04] | 0009 AC-3, AC-6, AC-18 ✓; 0010 AC-11 ✓; 0011 —; 0004 AC-6 (open half ✓, closing half ☐) | Covered — owner checks pending | 0004 AC-6 (closing half) |

### Actions

| ID | Requirement | Pri | Spec (status) | Proving ACs | Verdict | Open items |
| --- | --- | --- | --- | --- | --- | --- |
| FR-30 | Graceful quit on an app row after confirmation | P0 | [0014][s14] (In progress) | AC-2, AC-5, AC-7…AC-9 ✓; AC-11, AC-12, AC-17 ☐ | Covered — owner checks pending | 0014 AC-11 (M4 exit), AC-12, AC-13, AC-14, AC-17 |
| FR-31 | "Force quit" offered ~5 s later, second confirmation | P1 | [0014][s14] (In progress) | AC-4, AC-7, AC-8 ✓; AC-11 ☐ | Covered — owner checks pending | 0014 AC-11 |
| FR-32 | Deny-list: Finder, Dock, WindowServer, loginwindow, SystemUIServer, Breathbar | P0 | [0014][s14] (In progress) | AC-1, AC-5, AC-9 ✓ | Covered — owner checks pending | none of its own ACs; 0014 stays open for its other owner checks |
| FR-33 | "Show in Finder" for any storage item | P1 | [0020][s20] (In progress); data: [0018][s18] | AC-2, AC-3, AC-8 ✓; AC-12a, AC-12b ☐ | Covered — owner checks pending | 0020 AC-12a, AC-12b |

### Storage insights

| ID | Requirement | Pri | Spec (status) | Proving ACs | Verdict | Open items |
| --- | --- | --- | --- | --- | --- | --- |
| FR-40 | Category scan of the known heavy locations | P1 | [0018][s18] (In progress); supports: [0019][s19] | AC-1…AC-7, AC-15 ✓; AC-14 (agent part pass) ☐ | Covered — owner checks pending | 0018 AC-13, AC-14 (with FDA) |
| FR-41 | Background, low priority, cached, refreshed on demand or daily | P1 | [0018][s18], [0020][s20] (In progress) | 0018 AC-8…AC-12 ✓; 0020 AC-7 ✓ | Covered — owner checks pending | none of its own ACs; specs open for 0018 AC-13/14, 0020 owner set |
| FR-42 | "N places I can't see" with a guided Full Disk Access flow | P1 | [0019][s19] (In progress); data: [0018][s18]; supports: [0020][s20] | AC-1…AC-12, AC-19, AC-21 ✓; AC-13…AC-17, AC-20 ☐ | Covered — owner checks pending | 0019 AC-13…AC-17, AC-20 |
| FR-43 | Disk-full forecast per the health model | P0 | [0008][s08] (**Done**) | AC-1…AC-15 ✓ | **Covered** | — |

### Notifications

| ID | Requirement | Pri | Spec (status) | Proving ACs | Verdict | Open items |
| --- | --- | --- | --- | --- | --- | --- |
| FR-50 | Notification policy (events, hysteresis, cooldown, daily cap) | P0 | [0015][s15] (In progress) | AC-1…AC-7, AC-9, AC-13a ✓; AC-14…AC-16 ☐ | Covered — owner checks pending | 0015 AC-13…AC-19, AC-20b (12 deliveries logged since 2026-12-20; a banner seen is not recorded) |
| FR-51 | Settings: notifications off; mute per app | P1 | [0015][s15] (In progress) | AC-8, AC-10, AC-11 ✓; AC-17 ☐ | Covered — owner checks pending | 0015 AC-17 |

### Settings and lifecycle

| ID | Requirement | Pri | Spec (status) | Proving ACs | Verdict | Open items |
| --- | --- | --- | --- | --- | --- | --- |
| FR-60 | Launch at login via `SMAppService`, off by default | P0 | [0016][s16] (In progress) | AC-1…AC-3, AC-7 ✓; AC-16, AC-20, AC-24…AC-26 ☐ | Covered — owner checks pending | 0016 AC-16, AC-20, AC-24, AC-25, AC-26 |
| FR-61 | Language: system, pt-BR, English | P0 | [0009][s09], [0013][s13], [0016][s16] (In progress); supports: [0010][s10] | 0009 —; 0013 AC-1, AC-2, AC-7 ✓, AC-16 ☐ | Covered — owner checks pending | 0013 AC-16 (0016 AC-15 dropped, SPEC-0026) |
| FR-62 | Text size: Normal / Large / Extra large | P0 | [0009][s09], [0013][s13] (In progress); supports: [0010][s10], [0012][s12], [0020][s20] | 0009 AC-15 ✓; 0011 AC-18 ✓; 0012 AC-17 ✓; 0013 AC-15 ☐ | Covered — owner checks pending | 0013 AC-15, 0016 AC-19 |
| FR-63 | Theme follows the system (light/dark) | P0 | [0009][s09], [0013][s13] (In progress); supports: [0012][s12] | 0009 AC-14, AC-23 ✓, AC-27 ☐ | Covered — owner checks pending | 0009 AC-27, appearance session |
| FR-64 | ~~First-run onboarding explaining the three states~~ | — | [0026][s26] (In progress) | — | Removed (owner decision 2026-12-21) | — |
| FR-65 | Automatic updates: minisign, background download, "restart to update" | P1 | [0022][s22], [0021][s21] (In progress) | 0022 AC-1…AC-15 ✓, AC-16 ⏭; 0021 AC-8, AC-10, AC-11, AC-12 ✓, AC-13 ⏭ | **Covered — after publishing only** | none before publishing; ⏭ 0021 AC-13 (O-7, O-4), 0022 AC-16 (O-5b: ran 2026-12-22, owner confirms) |
| FR-66 | Reopening the app opens the panel (notch fallback) | P0 | [0002][s02], [0013][s13], [0016][s16], [0017][s17] (In progress) | 0002 AC-6, AC-11 ☐ (reopen via `open` seen); 0013 AC-17 ☐; 0017 AC-12 ☐ (notch fallback wording); 0010 AC-16 ✓ | Covered — owner checks pending | 0002 AC-6, AC-11; 0013 AC-17 (0016 AC-17 dropped, SPEC-0026) |

### Non-functional

| ID | Requirement | Pri | Spec (status) | Proving ACs | Verdict | Open items |
| --- | --- | --- | --- | --- | --- | --- |
| NFR-1 | CPU < 1 %, memory < 150 MB with the panel closed | req. | [0004][s04], [0005][s05], [0007][s07], [0009][s09], [0011][s11], [0013][s13], [0014][s14], [0015][s15], [0016][s16], [0018][s18], [0022][s22] (In progress); supports: [0006][s06], [0017][s17] | 0004 AC-7 ✓ (0.007 %, 51.8 MB); 0006 AC-20 ✓ (0.117 %, 52.9 MB); 0009 AC-24 ✓; 0011 AC-19 ✓ (0.178 %, 24 MB); 0005 AC-13 ☐ (debug run ✓); 0013 AC-21, 0015 AC-18 ☐ | Covered — owner checks pending | 0013 AC-21, 0015 AC-18; 0005 AC-13 release run or amendment (item 7) |
| NFR-2 | No App Nap defeat; utility QoS; WebView not kept awake | req. | [0002][s02], [0004][s04], [0005][s05], [0015][s15], [0018][s18], [0022][s22] (In progress); supports: [0006][s06] | 0004 AC-8 (drift and grep ✓; App Nap column ☐); 0002 AC-15 ✓ | Covered — owner checks pending | 0004 AC-8 (App Nap column) |
| NFR-3 | Per-process footprint ± 10 % of Activity Monitor; "available" matches Finder | req. | [0004][s04], [0005][s05], [0011][s11], [0018][s18] (In progress); supports: [0006][s06], [0012][s12], [0020][s20] | 0004 AC-4 ✓, AC-5 ☐; 0005 AC-7 ✓, AC-8 ☐; 0011 AC-15 ☐ (agent part ✓); 0012 AC-12 (dropped with the headline; its number check passed 2026-12-20); 0018 AC-14 (agent part) ✓ | Covered — owner checks pending | accuracy session (item 5 above) |
| NFR-4 | Private: no telemetry, no network except the updater; CSP denies other origins | req. | [0001][s01], [0009][s09], [0013][s13], [0015][s15], [0016][s16], [0018][s18], [0022][s22] (In progress); supports: [0008][s08] (Done), [0012][s12], [0019][s19], [0020][s20] | 0001 AC-8, AC-12 ✓, AC-6, AC-7 ☐ (partly: probe saw CSP blocks; baked CSP and `withGlobalTauri: false` checked with `strings`); 0022 AC-8, AC-9 ✓ | Covered — owner checks pending | 0001 AC-6/7 = 0002 AC-19 Web Inspector |
| NFR-5 | VoiceOver labels, keyboard, WCAG AA contrast, never colour alone | req. | [0002][s02], [0009][s09] (baseline), [0010][s10], [0011][s11], [0013][s13], [0014][s14], [0015][s15], [0016][s16], [0022][s22], [0023][s23], [0025][s25] (In progress); supports: [0006][s06], [0012][s12], [0017][s17], [0020][s20] | 0009 AC-10…AC-14, AC-22 ✓; 0002 AC-14 ✓; 0006 AC-9 ✓ (icon shapes); 0025 AC-1 ✓ (contrast) | Covered — owner checks pending | VoiceOver session (item 2), keyboard checks in 0013/0014/0016/0020 |
| NFR-6 | Bilingual; one shared catalog for Rust and React; CI check | req. | [0001][s01], [0003][s03], [0006][s06], [0009][s09], [0010][s10], [0011][s11], [0013][s13], [0014][s14], [0015][s15], [0016][s16], [0022][s22], [0023][s23] (In progress); supports: [0012][s12], [0017][s17], [0020][s20] | 0003 AC-3, AC-12 ✓; 0006 AC-1, AC-7 ✓; parity test in every UI spec ✓ | Covered — owner checks pending | 0006 owner checks (none about i18n); English on-screen checks in 0013 AC-16, 0014 AC-16 |
| NFR-7 | Unit tests for engine and formatting; CI runs fmt, clippy, test, tsc, vitest | req. | [0001][s01], [0003][s03], [0007][s07], [0015][s15] (In progress); supports: [0008][s08] (Done) | 0003 AC-1…AC-5 ✓, AC-10 ☐; 0007 AC-1…AC-19 ✓; 0015 — | Covered — owner checks pending † | 0007 AC-24/D13 (not about tests); 0003 AC-10 (owner Insights page, item 14; agent: Dependabot's first PR green) |
| NFR-8 | macOS 14+ on Apple Silicon | req. | [0001][s01] (In progress) | AC-4 ✓ (`LSMinimumSystemVersion = 14.0`, `arm64`) | Covered — owner checks pending | none of its own ACs; 0001 stays open for AC-6/AC-7 (Web Inspector, item 1); never run on macOS 14/15 (optional items in 0012, 0019) |
| NFR-9 | Signed with the self-signed certificate, SHA-256, documented Gatekeeper step, no paid account | req. | [0024][s24] (Done); [0015][s15], [0016][s16], [0021][s21], [0022][s22], [0023][s23] (In progress); supports: [0019][s19] | 0024 all ✓; 0021 AC-1…AC-12 ✓, AC-13 ⏭; 0023 AC-1…AC-10, AC-14, AC-16, AC-18 ✓, AC-17 not met, AC-11…AC-13 ⏭; 0022 AC-15 ✓; 0019 AC-16 ✓ | Covered — owner checks pending | item 13; ⏭ O-4, O-9 (with O-1) |
| NFR-10 | Source files under ~400 lines | req. | [0001][s01], [0013][s13], [0015][s15], [0016][s16], [0018][s18], [0022][s22] (In progress); supports: [0008][s08] (Done), [0012][s12], [0017][s17], [0019][s19], [0020][s20] | 0001 AC-12 ✓; a file-size AC in each implementing spec ✓ | Covered — owner checks pending | file-size ACs pass; every implementing spec is In progress for other checks (0001 for AC-6/AC-7, Web Inspector; 0022 only for AC-16 ⏭) |
| NFR-11 | Never destructive by default | req. | [0014][s14], [0018][s18] (In progress) | 0014 AC-1, AC-9 ✓ (deny-list tests); 0018 AC-15 ✓ (read-only); related, not in its header: 0020 AC-2, AC-3 ✓ | Covered — owner checks pending | 0014 AC-11 (confirmations on screen) |

## Decisions taken (2026-12-21)

No P0/P1 requirement is without a spec, and no spec leaves out part of a
requirement it claims. The four items that stopped O-7 on 2026-12-20 were
decided by the owner ("pode fazer" to all) and applied:

1. **Post-publish ACs inside a pre-publish gate.** O-7 is signed when every
   P0/P1 maps to a spec whose **pre-publish** ACs pass. ACs that can only
   pass after v1.0.0 is published are marked ⏭ "After publishing (do not
   block O-7)" in this sweep and in each spec's §4/§7 (no tick): SPEC-0021
   AC-13 (O-3), SPEC-0023 AC-11, AC-12 (O-4), AC-13 (O-9), AC-15 owner part
   (O-8, optional), SPEC-0022 AC-16 (O-5b). They are tracked under
   O-4/O-9/O-5b; SPEC-0021, SPEC-0022 and SPEC-0023 become Done after them.
2. **SPEC-0021 AC-12 reworded and passed.** It now reads: the draft's zip,
   installed by `scripts/install.sh` from a `file://` copy
   (`BREATHBAR_RELEASES_URL`), prints "checksum OK" and "signature OK",
   installs, and the app launches with no Gatekeeper prompt. Done on the
   owner's Mac on 2026-12-20 with `v0.1.0-rc.1` (SPEC-0023 §3.11 evidence 4,
   PR #46, devlog 2026-12-20-gatekeeper-macos27); SPEC-0021 §7, §9.
3. **Agent checks.** The O-7 agent follow-up ran them (see
   [Agent checks still open](#agent-checks-still-open-not-in-the-owner-checklist)):
   five closed or passed, the on-screen remainder of SPEC-0005 AC-13,
   SPEC-0009 AC-20 and SPEC-0012 AC-15/AC-16 moved to the owner checklist;
   three agent items stayed open; SPEC-0011 AC-13 and AC-15's agent part
   passed on 2026-12-21, so only SPEC-0003 AC-10's agent part is left.
4. **Status bookkeeping.** SPEC-0001 and SPEC-0003 are back to "In progress"
   (open boxes); SPEC-0012's Status and "Created / Done" lines list every
   open AC; SPEC-0011's header lists AC-11's hover as an owner check (as the
   checklist does); SPEC-0021 and SPEC-0022 headers say only ⏭ ACs are left.

## P2 and later (not required for v1.0)

| ID | Requirement | Pri |
| --- | --- | --- |
| FR-6 | Rich hover card instead of the native tooltip (Q6 may move it up) | P2 |
| FR-34 | Destructive cleanups (Trash, simulators, DerivedData), always confirmed | P2 |
| FR-52 | Notification action buttons | P2 |

None of these is implemented; SPEC-0020 states it is **not** FR-34.

## Owner sign-off

- [ ] I reviewed this table and accept it as M6 exit criterion 4 (O-7):
      every P0/P1 maps to a spec whose pre-publish ACs pass; post-publish ACs
      (⏭) are tracked under O-4/O-9/O-5b: ____ (date, notes)

[s01]: ../specs/SPEC-0001-project-scaffold.md
[s02]: ../specs/SPEC-0002-menu-bar-and-panel.md
[s03]: ../specs/SPEC-0003-continuous-integration.md
[s04]: ../specs/SPEC-0004-sampler-and-collectors.md
[s05]: ../specs/SPEC-0005-process-snapshot.md
[s06]: ../specs/SPEC-0006-tray-rendering-and-i18n.md
[s07]: ../specs/SPEC-0007-health-engine.md
[s08]: ../specs/SPEC-0008-disk-forecast.md
[s09]: ../specs/SPEC-0009-panel-shell-and-tokens.md
[s10]: ../specs/SPEC-0010-verdict-and-reasons.md
[s11]: ../specs/SPEC-0011-top-apps.md
[s12]: ../specs/SPEC-0012-storage-summary.md
[s13]: ../specs/SPEC-0013-settings-window.md
[s14]: ../specs/SPEC-0014-quit-and-force-quit.md
[s15]: ../specs/SPEC-0015-notifications.md
[s16]: ../specs/SPEC-0016-launch-at-login-and-onboarding.md
[s17]: ../specs/SPEC-0017-display-modes-c-and-d.md
[s18]: ../specs/SPEC-0018-category-scanner.md
[s19]: ../specs/SPEC-0019-full-disk-access.md
[s20]: ../specs/SPEC-0020-storage-section-v2.md
[s21]: ../specs/SPEC-0021-release-workflow.md
[s22]: ../specs/SPEC-0022-updater.md
[s23]: ../specs/SPEC-0023-install-guide.md
[s24]: ../specs/SPEC-0024-self-signed-identity.md
[s25]: ../specs/SPEC-0025-visual-refresh.md
[s26]: ../specs/SPEC-0026-remove-onboarding.md
[s27]: ../specs/SPEC-0027-app-icon.md
[s28]: ../specs/SPEC-0028-website.md
