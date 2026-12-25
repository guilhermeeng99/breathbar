# 2026-12-25 — Quit for programs that live in a bundle but are not apps

**Context:** the gap that the [post-release bug fixes](2026-12-24-post-release-bug-fixes.md)
left open in SPEC-0014 §6. It needed a small design change in a flow that ends
processes, so it got its own change.

## Steps
1. Checked the premise: a `python3` (Homebrew 3.15) started for the check runs from
   `Python.app/Contents/MacOS/Python`, and `NSRunningApplication` returns nil for it.
2. Wrote the rule in SPEC-0014 §3.5 ("Rows with no app"), then the code and tests.
3. Removed each part of the fix in turn; the tests for that part fail.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Quitting Homebrew's Python said the app would ask about unsaved work, then always failed, and force quit was never offered | The executable path predicts an app, but macOS has none for these processes. Only pids that the confirmation showed may be signalled, and it showed none | The tracker remembers that AppKit found no app for the row. The next confirmation lists every process, and quit and force quit follow the normal path |
| With only that, a second request sent before the next snapshot would end processes while the panel still showed the app text (found while designing it) | What Rust knows and what the user has seen change at different moments | Two sets: what AppKit answered, and what the last snapshot said. The command reads only the second; one test for that window |
| "Couldn't ask Python to quit" gave no reason to try again | One error for two situations | A `noApp` answer with its own line. The confirmation does not reopen by itself, because the second click of a double click would send it |

## Next
- The first confirmation of such a row still shows the app text, once per run of
  Breathbar. It ends nothing that it did not list (SPEC-0014 §6).
- Not clicked in the real panel: SPEC-0014 AC-22 in the
  [owner checklist](../owner-checklist.md).
