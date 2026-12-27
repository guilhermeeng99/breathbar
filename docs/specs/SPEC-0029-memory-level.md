# SPEC-0029: A memory level that matches what the Mac reports, and a visible reason

| Field | Value |
| --- | --- |
| Status | In progress (implemented 2026-12-25, public since v1.0.2 of 2026-12-27; owner check pending: AC-12). Approved by the owner on 2026-12-25: D1, D2 and D3 of §6.1 |
| Milestone | Post-M6 polish |
| Requirements | FR-12, FR-13 (visible reason, reduced form), FR-2 (icon level), NFR-6 |
| Related ADRs | — |
| Depends on | SPEC-0007 (health engine), SPEC-0010 (reason texts), SPEC-0011 (cards and the freeze rule), SPEC-0015 (`Critical` notification), SPEC-0025 (card header) |
| Branch / PR | `spec/0029-memory-level` (spec, #66), `spec/0029-implementation` (code) |
| Created / Done | 2026-12-24 / — |

## 1. Summary

The owner sometimes sees "10 GB / 16 GB" in **red** and cannot tell whether that is
right. The colour is not stale: the number and the colour come from the same
snapshot. But the red is misleading. It almost never comes from how much memory is
used. It comes from one rule: more than 200 MB written to swap within 2 minutes is
**Critical**, even while macOS itself reports normal memory pressure. And the panel
does not say why, because SPEC-0025 removed the visible reason.

This spec changes two things. Swap-outs alone give at most **Under strain**
("Pesado"); **Critical** also needs macOS to report memory pressure. And the Memory
and Processor cards show one short line with the reason whenever their figure is not
"All good".

## 2. Scope

**In scope**
- Rule R4 of SPEC-0007 split into a Strained and a Critical condition.
- One reason line in the Memory and Processor cards while their level is not OK.
- The measured values in the log line of each memory level change, so that the
  thresholds can be checked later against real use.
- The same line in the website's demo, which renders the app's own components.

**Out of scope**
- The thresholds of R1, R2, R3 and the CPU rules, and the 3-minute exit hold.
- The Storage card: its figure already shows what is wrong.
- The verdict card and the "Why" list, which stay removed (SPEC-0025 §3.2).
- The number shown as "used": it stays Activity Monitor's "Memory Used".

## 3. Design

### 3.1 Evidence

From Breathbar's own log on the owner's 16 GB Mac, 2026-12-20 to 2026-12-24:

| Fact | Value |
| --- | --- |
| Entries into memory Critical | 54, all with `top=Swapping` (R4) |
| … straight from OK to Critical | 45; macOS had not reported pressure for 60 s (R1) in any of them |
| Complete Critical episodes | 52, about 7 h 44 min in total |
| Length (min / median / max) | 4 min 55 s / 5 min 25 s / 41 min 34 s |
| Episodes of 5 min 30 s or less | 54% |

One short burst gives about 5 minutes of red: it stays in the 120 s window and is
then followed by the 180 s exit hold. So more than half of the red periods look like
a single burst. In a 1-minute measurement on the same Mac, with
9.7–11.8 GiB used, the kernel's pressure level was normal and nothing was being
swapped out.

**What the log cannot say:** the pressure at the moment of each entry, because it is
not logged. §3.5 fixes that.

macOS writes memory that has been idle for a long time to swap while it still has
room, so a burst alone does not show that the Mac is short of memory. Swapping
**while** the kernel reports pressure does.

### 3.2 The rule (changes SPEC-0007 §3.2, §3.5 and the health model)

| # | Rule → reason kind | Severity | Holds when |
| --- | --- | --- | --- |
| R4 | `Swapping` | **Strained** (was Critical) | swap-out delta over 120 s `> SWAPOUT_HEAVY_BYTES` |
| R4c (new) | `Swapping` | Critical | R4's condition **and** `pressure_level ≥ Warn` held `≥ SWAPOUT_CRITICAL_WARN_FOR` |

- `SWAPOUT_CRITICAL_BYTES` is renamed `SWAPOUT_HEAVY_BYTES`; its value stays
  200 MB. `SWAPOUT_CRITICAL_WARN_FOR` is new: 30 s, so one odd sample does not turn
  the icon red. It reads R1's streak (`mem_warn`).
- R2 (kernel Critical for 30 s → Critical) does not change, so red still appears
  without any swapping when macOS says memory is critical.
- R4c has its own `RuleState` and exit hold. When it clears while R4 holds, the level
  steps down from Critical to Strained. `dims.memory.clearing` covers R1, R3 and R4
  at Strained, and R2 and R4c at Critical.
- One reason per kind, as for R1/R2: a single `Swapping` reason, Critical while R4c
  is active, with the start of the rule that gives its severity.
- After a gap or a wake, `mem_warn` starts again, so R4c cannot hold for 30 s. R4
  needs no coverage, as today.

Results for the user:

| Situation | Today | With this spec |
| --- | --- | --- |
| Burst of swap-outs, macOS reports normal pressure | Critical, red, ~5 min | Under strain, amber, ~5 min |
| Swap-outs while macOS has reported pressure for 30 s | Critical | Critical |
| macOS reports critical pressure for 30 s | Critical | Critical |
| macOS reports pressure for 60 s, no swap-outs | Under strain | Under strain |

The tray icon and its word, VoiceOver and the notifications follow the level by
themselves; only the words for a plain burst change (§3.3). The `Critical`
notification ("Seu Mac está sobrecarregado") needs 2 minutes of live Critical, so it
stops for plain bursts. `Strained` never notifies (SPEC-0015).

### 3.3 The reason line

While a card's level is not OK, one line under its header says why:

```text
Memória                          10,2 GB / 16 GB      ← amber or red, as today
O Mac está usando o disco como memória extra.
```

- **Text:** the sentence the app already has for that reason (`verdict.sentence.memory`,
  `.swap`, `.cpuBusy`, `.runaway`), which VoiceOver and notifications use too.
  `reasonSentence(reason)` comes out of `verdictSentence` in `src/lib/reasons.ts`,
  so there is one mapping.
- **A plain burst does not say "Falta memória".** Today every memory reason does, in
  the sentence and in the tooltip, but swap-outs alone do not show a shortage (§3.1).
  A `Swapping` reason of Strained severity gets its own words, used by the line,
  VoiceOver and the tooltip:

  | Key | pt-BR | en |
  | --- | --- | --- |
  | `verdict.sentence.swapping` | O Mac está usando o disco como memória extra. | Your Mac is using the disk as extra memory. |
  | `tray.reason.swapping` | Usando o disco como memória | Using the disk as memory |
  | `tray.reason.swappingTopApp` | Usando o disco como memória: {app} usa {size} | Using the disk as memory: {app} uses {size} |
  | `tray.short.swapping` | usando o disco como memória | using the disk as memory |

  A Critical one, and every other memory reason, keep "Falta memória…".
- **While the problem is over but the level is still held** (`easing`, §3.4), the
  line ends with a new sentence, `apps.usage.easing`: "Já está melhorando." / "It's
  easing now." This answers "why is it still red?".
- **Look:** muted secondary text (`--bb-muted`); the level colour stays only on the
  figure. It wraps instead of being cut, at every text size. No icon, no button.
- **Which reason:** one only, the card's leading reason (§3.4): a cause that is still
  going on comes before one that has ended.
- **No line** when the level is OK, before the first snapshot, and in Storage.
- **Nothing moves under the pointer.** The cards are stacked, so a line that appears
  in Memory pushes Processor and Storage down, with their buttons. While the pointer
  or the focus is anywhere **inside the panel**, footer included, no line appears,
  disappears or changes; the lines catch up when it leaves. "Focus" means the focus
  of a control, put there by the keyboard or VoiceOver. The scroll area, where the
  focus rests while nobody uses the keyboard (SPEC-0009 §3.7), does not count, and
  neither does the focus that a click leaves behind. The figures and their colours stay
  live. The order of the rows keeps its own freeze per card (SPEC-0011 rule 8).
- **VoiceOver:** plain text read after the figure. It is not a live region; the
  verdict's announcement already exists.

This also explains the Processor figure, which can be amber at 10–12% of the whole
Mac when one app has kept a core busy in the background for 5 minutes.

### 3.4 Data

`HealthReport.reasons` is cut to three across all dimensions, so a card's reason can
be missing from it. The engine therefore also returns, for each of the two
dimensions, its leading reason and whether the problem is easing:

- `HealthReport.leading: Leading { memory: Option<Lead>, cpu: Option<Lead> }`, with
  `Lead { reason: Reason, easing: bool }`. `leading.x.is_some()` exactly when
  `dims.x.level != Ok`.
- **`reason`:** the first in SPEC-0007 §3.8 order among the active rules that give
  the dimension its current level and are **not** `clearing()`; if all of them are
  clearing, the first of those. Without this, an app that was quit 1 minute ago
  could be named instead of the one that is still busy, because the older rule sorts
  first. `HealthReport.reasons` uses the same order, so the tooltip, VoiceOver and
  the card name the same cause. Exception: swap growth (R3) and swap-outs (R4) are one
  cause, so while R3 goes on, R4 counts as going on too, unless macOS also reports
  pressure (R1).
- **`easing`:** true when the dimension's condition has been false for 30 s in a row
  (`EASING_AFTER`, new). The condition is any of: pressure ≥ Warn, the swap-out delta
  of R4, R3's rule, `cpu.total_pct` ≥ 85%, or an app hot in the background. A wake
  or a data gap empties the swap windows, so until they are covered again (120 s for
  R4, 600 s for R3) the swap parts count as still true while their rule is active.
  `DimState.clearing` cannot be used here: it is also true while a cause that goes on
  is covering its window again, for example for 2 minutes after one lower CPU sample
  or after a wake. `clearing` keeps its meaning for SPEC-0015.
- `HealthReport::forced` (`BREATHBAR_FORCE_LEVEL`) sets `leading.memory` to its one
  reason with `easing = false`, and `leading.cpu` to `None`.
- `UsageDto` gains `memoryReason`, `cpuReason` (`ReasonDto | null`) and
  `memoryEasing`, `cpuEasing` (`boolean`). No new command or event.

### 3.5 Log

Each memory level change adds what the rule saw, at `info`:

```text
health: memory Ok → Strained (level=1 pct=38 swapout=412MB/120s swap=2.1GB)
```

Numbers only: no app names. The log stays on the Mac, as today.

### 3.6 Files

| File | Change |
| --- | --- |
| `src-tauri/src/health/thresholds.rs` | rename, two new constants, `values_match_the_health_model` |
| `src-tauri/src/health/engine.rs`, `engine_parts.rs` | R4c, levels, `clearing`, one `Swapping` reason, `leading` and `easing`, log line |
| `src-tauri/src/health/mod.rs`, `forced.rs`, `window.rs`, `runaway.rs` | `Leading` and its forced form; what `easing` needs to know |
| `src-tauri/src/health/rank.rs` | a cause that is still going on sorts before one that is only held |
| `src-tauri/src/panel_dto/usage.rs`, `src/lib/ipc.ts`, `src/test/fixtures/*.json` | the four new fields |
| `src/lib/reasons.ts` | `reasonSentence` |
| `src/app/sections/top-apps/usage-reason.tsx` (new), `top-apps-section.tsx`, `src/styles/top-apps.css` | the line |
| `src/app/panel-shell.tsx`, `src/stores/panel-store.ts` | the panel-wide freeze of the lines |
| `src-tauri/src/tray/view.rs` | the tooltip and label words of a Strained `Swapping` |
| `locales/pt-BR.json`, `locales/en.json` | `apps.usage.easing` and the four keys of §3.3 |
| `site/src/demo/scenes.ts`, `vite.config.ts` | the new fields per scene; component tests under `site/` |
| `site/shots/render.sh`, `site/shots/index.html` | a taller frame: the "Under strain" panel gains a line, and today's fixed 889 px is already full |
| `site/public/panel.png`, `site/public/og.png`, `docs/images/readme/hero-*.png` | rendered again from that scene |

Documents changed in the same PR: `docs/product/health-model.md` (Memory table, and
the easing delay under "Smoothing and hysteresis"), `docs/product/ux-spec.md` (the
cards, the tooltip); a row in the changes table of SPEC-0006 (tooltip), 0007, 0010
(its sentences are visible again), 0011, 0015 and 0025, with a note in SPEC-0025
§3.2, whose decision this reverses in part (that spec gets a changes section if it
still has none), 0017 (the colour of its memory number) and 0028 (the pictures);
`docs/product/requirements.md` (FR-13), `docs/architecture/overview.md`,
`docs/owner-checklist.md`, `CHANGELOG.md`, the roadmap and a devlog entry.

### 3.7 Alternatives considered

| Alternative | Why not |
| --- | --- |
| Only add the reason line | Red would still say "critical" while macOS reports normal pressure |
| Raise the 200 MB limit | No data says which value is right; §3.5 collects it |
| Swap-outs alone never change the level | Heavy swapping can be felt as slowness before the kernel reports pressure, and Breathbar exists to explain that slowness |
| A shorter exit hold for R4 | Brings back a flickering icon, which the hold was made to stop |
| Colour by percentage used | macOS fills memory on purpose; the health model rejects "used" as a signal |

## 4. Acceptance criteria

- [x] AC-1: Swap-outs of 200 MB + 1 byte in 120 s with `pressure_level` Normal →
      memory Strained with one `Swapping` reason of Strained severity; exactly 200 MB
      → OK.
- [x] AC-2: The same swap-outs with `pressure_level` Warn → Strained until Warn has
      been held for 30 s, then Critical; one `Swapping` reason, Critical.
- [x] AC-3: From Critical by R4c, pressure back to Normal while swap-outs go on →
      Strained 180 s later, not OK. `dims.memory.clearing` is true during those
      180 s, and `easing` is false, because the swap-outs go on.
- [x] AC-4: Kernel Critical for 30 s with no swap-outs → Critical, as before.
- [x] AC-5: A burst with Normal pressure never produces the `Critical` notification;
      R4c live for 2 min does.
- [x] AC-6: `leading.memory` and `leading.cpu` are `Some` exactly when that level is
      not OK, also when more than three reasons are active and under a forced level.
      Two runaway apps, the older one quit → `leading.cpu` names the one still busy.
- [x] AC-7: The Memory and Processor cards show the reason sentence when not OK and
      nothing when OK, in both languages; with `easing`, the easing sentence follows
      it. For a Strained `Swapping`, neither the line, the VoiceOver verdict nor the
      tooltip says that memory is short.
- [x] AC-8: While the pointer or the focus is inside the panel, no reason line
      appears, disappears or changes: pointer in Processor or in the footer, memory
      level changes. The lines update after leaving. The figures' colours change at
      once.
- [x] AC-9: Each memory level change logs the four values of §3.5.
- [x] AC-10: The site's demo shows the line in the Memory card in "Under strain", and
      no line in "All good" or in "Critical", which is a full disk (§3.3).
      `site/public/panel.png` shows the whole panel; `og.png` and `hero-*.png`, which
      are cut by design, show the new line.
- [x] AC-11: The docs of §3.6 match the code, and all checks in `AGENTS.md` pass.
- [ ] AC-12 (owner): in normal use, the panel's colours make sense together with the
      line, in light and dark and at the largest text size.
- [x] AC-13: `easing` is true from 30 s after the condition ends until the level
      drops. It stays false when the processor goes 95% → one sample at 84% → 95%,
      and after a wake with the cause still there, swap-outs at normal pressure
      included.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 to AC-4 | `health::tests::memory`, `health::tests::hysteresis` | yes |
| AC-5 | `notify` policy tests fed by the engine's report | yes |
| AC-6, AC-13 | `health::tests` with four active reasons, two runaways, one low sample, an epoch change; `forced` tests | yes |
| AC-7, AC-8 | `usage-reason.test.tsx`, `panel-shell.test.tsx`, `reasons.test.ts`, the tray view tests | yes |
| AC-9 | unit test of the function that formats the values | yes |
| AC-10 | `scenes.test.ts` for the data, a new component test that renders each scene's Memory card, and a look at the new pictures | partly |
| AC-11 | CI, and a review of the diff against §3.6 | partly |
| AC-12 | manual: the owner's Mac, over a few days | no |

## 6. Risks and open questions

### 6.1 Decisions by the owner

All three were approved as recommended on 2026-12-25.

| # | Question | Recommendation |
| --- | --- | --- |
| D1 | Should swap-outs alone be **Under strain** (amber), with Critical only when macOS also reports pressure? | Yes (§3.2) |
| D2 | May the panel show one reason line again? SPEC-0025 removed the visible reason by your decision of 2026-12-21. | Yes, only in a card that is not OK (§3.3) |
| D3 | Should the line add "Já está melhorando." when the problem is over and only the 3-minute hold keeps the colour? | Yes: it answers "why is it still coloured?" |

D1 and D2 are independent: either one can be approved without the other. D3 needs D2,
and the new words for a plain burst (§3.3) come with D1.

### 6.2 Risks

- **Amber may still feel too frequent.** The same bursts now give amber instead of
  red: at the rate of §3.1, about 13 times a day. The logged values (§3.5) will show
  whether to require a minimum pressure for R4 as well, as R3 does with 70%.
- **A real problem shown one level lower.** If the Mac swaps heavily and the kernel
  stays at Normal, Breathbar says "Under strain" and does not notify. R1 and R2 still
  react as soon as the kernel does.
- **More text in the panel.** One line per card, only when something is wrong.

## 7. Verification

On 2026-12-25, on the branch `spec/0029-implementation`.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | Pass | `health::tests::memory_level::ac1_*`, `memory::ac4_swapouts` |
| AC-2 | Pass | `ac2_swap_outs_with_pressure_become_critical_after_30_s` |
| AC-3 | Pass | `ac3_critical_steps_down_while_swap_outs_go_on` |
| AC-4 | Pass | `ac4_kernel_critical_needs_no_swap_outs` |
| AC-5 | Pass | `notify::tests::critical::swap_outs_notify_only_with_kernel_pressure`: 30 min of swap-outs, 0 notifications at Normal and 1 at Warn |
| AC-6 | Pass | `ac6_*`; `check_leading` also runs on every step of every engine test |
| AC-7 | Pass | `usage-reason.test.tsx`, `reasons.test.ts`, `tray::view` `swapping_words` |
| AC-8 | Pass | `usage-reason.test.tsx`; the mouse flow of the demo in `memory-card.test.tsx`; also with a real pointer over the demo |
| AC-9 | Pass | `ac9_logged_values` |
| AC-10 | Pass | `site/src/demo/memory-card.test.tsx`; the four pictures looked at |
| AC-11 | Pass | the commands of `AGENTS.md`; CI on the PR |
| AC-12 | Owner | [owner checklist](../owner-checklist.md), SPEC-0029 |
| AC-13 | Pass | `health::tests::easing::ac13_*`: a burst, one low CPU sample; pressure, swap-outs, swap growth and a runaway that go on, also after a wake; an app that comes to the front; a wake while it is easing |

Each part of the rule was undone in turn, 28 changes in all (R4c, `clearing`, every
condition of `easing`, every kind of reason in the order and the order's place, the
four fields, the tooltip words): at least one test fails every time. The line was looked at in the
demo, in light and dark, in both languages, and at the largest text size, where it
wraps to 2 or 3 lines and is not cut. **Not checked:** the panel of a built app, and
VoiceOver.

## 8. Implementation log

**2026-12-25.** Built on the branches of #64, #65 and #66, before they were merged.

- **Focus.** The spec said that any focus inside the panel holds the lines. The panel
  focuses its scroll area when it opens, so they would never have changed. Only the
  focus of a control counts (§3.3). In Chromium, where the site's demo runs, a clicked
  button also keeps the focus: after a quit by mouse, "Not enough memory" stayed under
  a green number until the next click. So focus counts only until a click, and again
  from the next key press.
- **One order.** With new words for a plain burst, the order of the reasons shows: the
  tooltip said "using the disk as memory" for a burst that was over, while the card
  said "Not enough memory" for the pressure that had followed. Both now use the order
  of §3.4.
- **Swap-outs and swap growth.** Both rules have the same average rate (1.67 MB/s), so
  they hover around their limits together. With the order alone, the sentence changed
  up to 36 times an hour in a simulation of 30 one-hour runs per rate; as one cause, 7
  times at most. The older one is named, which can be the plain-burst sentence: it is
  still true.
- **VoiceOver after a click.** Focus that VoiceOver moves without a key event, in a
  panel that was clicked before, does not hold the lines until a key is pressed.
- **Pointer.** The card listens to "move" as well as "over": it is the same element
  after a hide, so a pointer that is already over it causes no new "over".
- **`easing` after a gap.** The 30 s start again after a wake or a data gap. With an
  active swap rule they start only when its window is covered (120 s for R4, 600 s for
  R3), so after a wake "Já está melhorando." may not come back before the level drops.
- **Log.** `level` is the kernel's own number: 1, 2 or 4.
- **Demo.** Quitting Chrome in the demo turns the figure green at once, but the line
  stays until the pointer leaves the panel, like the rows (rule 8 of SPEC-0011). In
  the app, the 3-minute hold comes first.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-25 | Status Approved; D1, D2 and D3 as recommended | Owner decision |
| 2026-12-25 | Implemented; status In progress (owner check AC-12). §3.3: only the keyboard focus of a control holds the lines; §3.4: `reasons` uses the order of the cards; §3.6: the files really changed | §8 |
| 2026-12-27 | Status: public in v1.0.2, so AC-12 can start | [Release 1.0.2](../devlog/2026-12-27-release-1.0.2.md) |
