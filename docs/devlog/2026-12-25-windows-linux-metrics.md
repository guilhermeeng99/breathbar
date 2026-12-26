# 2026-12-25 — Windows and Linux: metrics and levels

**Context:** [SPEC-0031](../specs/SPEC-0031-windows-linux-metrics.md), step 4 of
[SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md) §3.8.

## Steps
1. Memory, processor, disk, power saving and clocks of both systems. The parsers and the
   levels are pure and run in tests on a Mac; the system calls are a thin layer.
2. Tests named `live_ci` compare the numbers with a second source on the CI computers.
3. An independent review, then a fix with a test for each confirmed finding.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| A Linux computer with 64 GB would have been red with 15 GB free (found in review) | The kernel counts the wait of a container at its own limit as pressure of the whole computer, and our gate was a share of the memory without an upper limit | With more than 4 GB available nothing is called "short of memory": one constant for pressure, swap-outs and swap growth, off macOS |
| The app in front would have been reported "in the background" after Windows+L (found in review) | The lock screen is a window of its own, so the user's app was not in front any more | While the session is locked, or cannot say so, the app in front is unknown, and that rule stays quiet |
| A ticked criterion had no test for the condition that decides which swap-outs count (found in review) | The condition was inside the code that only a real system runs | It is a pure function now |
| A live test passed on one Linux computer of CI and failed on the next: our swap was 0, that of `free` 3 GB | Three of twelve of these computers have their swap in zram. That is memory, so the app leaves it out, and the test did not know it | The test asks `swapon` which part is zram. So both kinds are tested now |

## Next
- The levels come from other programs and from judgement. Only days of use on real computers
  can calibrate them: the log has a line for that.
