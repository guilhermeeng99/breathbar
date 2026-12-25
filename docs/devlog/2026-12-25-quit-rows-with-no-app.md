# 2026-12-25 — Quit for programs that live in a bundle but are not apps

**Context:** the gap that the [post-release bug fixes](2026-12-24-post-release-bug-fixes.md)
left open in SPEC-0014 §6. It needed a small design change in a flow that ends
processes, so it got its own change.

## Steps
1. Checked the premise: a `python3` (Homebrew 3.15) started for the check runs from
   `Python.app/Contents/MacOS/Python`, and `NSRunningApplication` returns nil for it.
2. Wrote the rule in SPEC-0014 §3.5 ("Rows with no app"), then the code and tests.
3. Removed each part of the fix in turn; the tests for that part fail.
4. An independent review of the pull request found four more problems (the last four
   rows of the table and the owner check's text). Fixed in the same change.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Quitting Homebrew's Python said the app would ask about unsaved work, then always failed, and force quit was never offered | The executable path predicts an app, but macOS has none for these processes. Only pids that the confirmation showed may be signalled, and it showed none | The tracker remembers that AppKit found no app for the row. The next confirmation lists every process, and quit and force quit follow the normal path |
| With only that, a second request sent before the next snapshot would end processes while the panel still showed the app text (found while designing it) | What Rust knows and what the user has seen change at different moments | The command reads what the last snapshot said, not what AppKit answered since; one test for that window |
| "Couldn't ask Python to quit" gave no reason to try again | One error for two situations | A `noApp` answer with its own line. The confirmation does not reopen by itself, so the list is always opened on purpose |
| A process that started while the confirmation was open got `SIGTERM` too (review; for own rows and tools of a closed app, since the first version) | The command took both the targets and "what was shown" from Rust's newest process data, which can be newer than the panel | The tracker records `(pid, start time)` of what each snapshot named, once it was sent. A graceful request signals nothing outside that record, and nothing for a row that is not in it |
| The confirmation of a row that had left the snapshot kept an old list and an active button (review) | A frozen row keeps its last data | The confirmation closes when its row leaves the snapshot |
| After `noApp` the keyboard focus went to the scroll area, not to the trigger (review) | WebKit takes the focus from a button that becomes `disabled`, and the snapshot that arrives next moves it on | `aria-disabled` while the call is in flight |
| A fast third click could confirm the new list unread (review) | The status line moves the buttons under the pointer | The trigger and the OK button ignore clicks with `event.detail > 1` |

## Next
- The first confirmation of such a row still shows the app text, once per run of
  Breathbar. It ends nothing that it did not list (SPEC-0014 §6).
- What is left of the "started since" window is the few milliseconds between a
  snapshot reaching the WebView and the panel drawing it (SPEC-0014 §6).
- Not clicked in the real panel: SPEC-0014 AC-22 in the
  [owner checklist](../owner-checklist.md).
