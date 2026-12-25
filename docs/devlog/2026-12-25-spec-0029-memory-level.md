# 2026-12-25 — SPEC-0029: memory level and visible reason

**Context:** the owner saw "10 GB / 16 GB" in red and could not tell if it was right.
The [audit](2026-12-24-post-release-audit.md) found that the colour was not stale but
the rule was too harsh, and that the panel did not say why. The owner approved the
three decisions of [SPEC-0029](../specs/SPEC-0029-memory-level.md) today.

## Steps
1. Split rule R4: swap-outs alone are Strained; Critical also needs 30 s of pressure
   reported by macOS.
2. Added each card's own reason and the "easing" flag to the health report, then the
   line in the Memory and Processor cards, with its panel-wide freeze.
3. Gave a plain burst its own words, in the line, VoiceOver and the tooltip.
4. Undid each part of the rule in turn to see that a test fails.
5. Rendered the site and README pictures again; the panel grew from 889 to 932 px.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| "Freeze while the focus is in the panel" would have frozen the lines forever | The panel focuses its scroll area every time it opens | Only the focus of a control counts |
| After a hide, the freeze could miss a pointer that was already over the panel | The card is the same element, so the browser sends no new "enter" | Listen to pointer moves too; hiding resets the state |
| `clearing` could not be used to say "it's easing" | It is also true while a cause that goes on fills its window again, up to 2 min after a wake | A separate streak of "the condition is false", where an active swap rule counts as true until its window is covered |
| The new `clearing` of R4 had no test: removing it broke nothing | The old test looked at the level only | Assert it in the test of the burst |

## Next
- Owner check AC-12: a few days of normal use. The log now has the pressure and the
  swap-outs of each change, which will show if 200 MB is the right limit.
- Not checked: the panel of a built app on screen, and VoiceOver.
