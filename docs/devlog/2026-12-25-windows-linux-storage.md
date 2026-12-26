# 2026-12-25 — Windows and Linux: storage scan and system links

**Context:** [SPEC-0034](../specs/SPEC-0034-windows-linux-storage.md), step 7 of
[SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md) §3.8. Two dangers shaped it: a
scan that makes OneDrive or a server send files, and a scan that leaves its folder through a
link.

## Steps
1. Readers that open folders without following links or mounts, and never open a file.
2. The places of each system, and a gate that refuses everything else.
3. Opening folders, tools and pages of the system.
4. An independent review, a fix with a test for each confirmed finding, and a second review.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Each start could have mounted a network drive, or waited for a server that is off (found in review) | The user's folders were resolved with `canonicalize`, which follows a link anywhere | Links are read one by one, and one that leads out is not followed |
| One test failed on the first real Linux: a link was "not there" instead of "refused" | With `O_NOFOLLOW` the kernel answers `ENOTDIR` for a link in the last place | That flag is gone: the other flags refuse the link and say `ELOOP` |
| The disk of a running WSL or Docker would have had its size of the last shutdown (found in review) | Windows updates the size in a folder's listing when the file is closed | The size is asked by name, which opens nothing. A test on real Windows shows both numbers |
| An empty `OneDrive` variable would have hidden the whole home (found in the second review, in a fix of the first) | Every path is "below" an empty path | Such values are dropped first |
| The Linux computer of CI had no cache folder, no trash and no Downloads, so its tests proved little | It is a server | CI makes the folders, and the test asks for them in the result |

## Next
- OneDrive, real file managers, a WSL disk and the time of a scan with much in the home need
  people: [Testing a preview](../test-preview.md).
