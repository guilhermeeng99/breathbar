# 2026-12-25 — Windows and Linux: notifications, login and packages

**Context:** [SPEC-0035](../specs/SPEC-0035-windows-linux-packages.md), the last step of
[SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md) §3.8.

## Steps
1. "Open at login" and notifications of each system.
2. A workflow that builds the packages, installs them in a clean system, starts them and
   collects them. It publishes nothing.
3. A script for the owner that makes a GitHub pre-release of such a run, and checks before and
   after that Macs still find their own release.
4. Guides for friends, a list for testers and a form for bugs.
5. Two reviews, a fix with a test for each confirmed finding.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| The guide would have told a reader in Portuguese to delete a good file (found in review) | `sha256sum` translates its answer: "SUCESSO" instead of "OK" | The command asks for the answer in English |
| The AppImage closed with the terminal that started it (found in review) | The end of a terminal ends its programs | The command starts it apart from the terminal |
| A preview with a missing file could have been published (found in review) | After a failed upload `gh` keeps the draft, and only names were compared | Each file must be complete, and the script says how to remove the draft |
| A preview workflow cannot run from a branch | GitHub starts it only when the file is on `main` | It ran on a throwaway branch with another trigger; the first real run comes after the merge |

## Next
- The owner approved the merge of the eight steps. Next the owner starts "Preview" and publishes
  the pre-release ([releasing.md §9](../process/releasing.md#9-previews-for-windows-and-linux-owner)).
  Then friends test with [Testing a preview](../test-preview.md).
- A later spec: updates and a joint release on the three systems.
