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
| Some parts of the rule had no test: undoing them broke nothing | The tests looked at the level, or at one kind of cause | 28 parts undone in turn; each one now fails a test |
| Tooltip "Using the disk as memory" while the card said "Not enough memory" (found in review) | The list of reasons put the older one first, also when it was over | One order for both: a cause that goes on comes first. A check runs on every step of every engine test |
| With that order, the sentence could change 36 times an hour while swap grew slowly (found in the second review) | The two swap rules have the same average rate, and the one without a streak kept going on and off | Swap growth and swap-outs count as one cause; measured: 7 times an hour at most |
| After a click in the footer, the first Tab did not hold the lines (found in the second review) | WebKit moves the focus to an element outside the card, where the card's key handler does not hear it | Listen for keys on the document |
| In the site's demo, after quitting Chrome by mouse, "Not enough memory" stayed under a green number (found in review) | Chromium leaves the focus on a clicked button, and focus holds the line; WebKit, so the app, does not | Focus counts for the keyboard only |
| `panel.png` came out without the panel's arrow, once (found in review) | The demo placed the arrow with the first height, one animation frame after the first paint; a capture in between has none | Place it when the panel starts to listen |

## Next
- Owner check AC-12: a few days of normal use. The log now has the pressure and the
  swap-outs of each change, which will show if 200 MB is the right limit.
- Not checked: the panel of a built app on screen, and VoiceOver.
