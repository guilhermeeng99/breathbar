# 2026-12-25 — Windows and Linux: the specs

**Context:** the owner asked for Breathbar on Windows and Linux, for friends to test, with
one condition: it must not harm the Mac in any way. Milestone M7,
[ADR-0012](../architecture/decisions/0012-windows-and-linux.md).

## Steps
1. Read the whole code, area by area, and noted what is tied to macOS and what is not. The
   engine, the notification policy, the scan rules and the panel are already neutral; the
   edge is not (sampler, processes, quit, tray, folder reader, login item, packages).
2. Wrote the decision (ADR-0012) and the frame
   ([SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md)), with the proof that
   each pull request must give that macOS did not change.
3. Wrote one spec per area: [metrics](../specs/SPEC-0031-windows-linux-metrics.md),
   [processes and quit](../specs/SPEC-0032-windows-linux-processes-and-quit.md),
   [tray and panel](../specs/SPEC-0033-windows-linux-tray-and-panel.md),
   [storage](../specs/SPEC-0034-windows-linux-storage.md) and
   [packages](../specs/SPEC-0035-windows-linux-packages.md). Every system call named in them
   was type-checked for its system from a Mac.
4. Three independent reviews: facts, safety, and agreement between the specs. They gave 48
   findings; all were right and all were applied. A fourth reader checked the corrections
   and found 13 smaller problems, most of them caused by the corrections; those are fixed
   too.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Closing Outlook would also have closed Word (found in review) | Both live in one folder, and the draft joined every program to the app that started it from there | A program with its own window and another name is never joined. Two rows for one app are better than one row for two |
| On Windows, a click in the instant a new list arrives could have ended a program nobody had seen (found in review) | The page sent only the row, and Rust used the newest list | The click carries the number of the list on screen; an unknown number touches nothing |
| A healthy 64 GB Linux computer would have been red with 3 GB free (found in review) | Percentages without a cap, and a pressure figure that also counts one container at its own limit | Caps, and the pressure figure counts only with less than a quarter of the memory free |
| The proof "no Mac text changed" could not fail (found in review) | It compared the texts of a branch with themselves | It compares them with `main` |
| The command that hides a wrong preview could have hidden the Mac release (found in review) | It was printed for every failure | It is printed only for a `preview-` tag |
| Clippy for Windows and Linux stopped in C code (`ring`) and in the resource compiler | A Mac has no compiler for those systems | [`scripts/check-other-systems.sh`](../specs/SPEC-0030-windows-and-linux-foundation.md) uses stand-ins that write empty files: it checks types, and builds nothing |

## Next
- Step 2 and 3 of SPEC-0030 §3.8, then the five areas.
- Nothing ran on Windows or Linux yet. The names of programs, the levels and the look need
  real computers: [Testing a preview](../test-preview.md).
