# 2026-12-25 — Windows and Linux: the foundation

**Context:** steps 2 and 3 of [SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md)
§3.8. No feature yet: the app builds and starts on the three systems, and the Mac app is the
same as before.

## Steps
1. Moved the rules that every system needs out of files that only macOS can compile. A table
   of old and new places is in the spec.
2. Put each system's code in sibling files with stubs, so that the five areas can be written
   at the same time.
3. Added texts for Windows and Linux on top of the base texts, and a test that none of them
   names a thing of the Mac.
4. Added the CI jobs `Windows` and `Linux`. They also start the app, and save a picture of
   the screen.
5. Compared `main` and the new code on a Mac: dependency tree, test names, texts, live quit
   and sampler checks, the log and the scan result of both apps, a local release dry run.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Nobody has a Windows or Linux computer | — | The CI computers are real ones. Tests named `live_ci` run on them, and the picture of the screen shows the look |
| The CI jobs of the first draft would have stayed green with a panic at start (found in review) | Nothing ran the program: tests and builds do not call `run()` | `scripts/check-start.sh`: the app must still run after 20 s |
| The macOS jobs of two pull requests were "cancelled" after 15 minutes with no step | GitHub had no free macOS computer | Asked again; nothing was wrong in the code |

## Next
- The five areas, SPEC-0031 to SPEC-0035.
