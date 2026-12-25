# 2026-12-24 — Post-release bug fixes

**Context:** after v1.0.1, the owner asked for a general check of the docs, the specs
and the code. This entry covers the bugs found and fixed; each one has a test that
fails on the old code or, for the dark wake and the app-row DTO, tests of the new rule.

## Steps
1. Read the code against the specs, and Breathbar's own log against `pmset -g log`.
2. Ran every CI check on the unchanged `main`; one installer test failed.
3. Fixed each bug with its spec, and ran the new tests on the old code: they fail there.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| "Quit Xcode?" said the app would ask about unsaved work, then ended `git` processes started from a terminal | When no process of the row is an app executable, the planner signals every process, but the confirmation always used the app text | `quitAsksApp` in the row data picks the text; without an app to ask, every process is listed, and the "still open" line does not mention a save window (SPEC-0014 §3.1). One case is left, see Next |
| The Android emulator, in front, was "using the processor in the background" | Rows started from a terminal were assumed to have no window; only the terminal's pids were checked | The row's own pids count too (SPEC-0007 §3.6) |
| The runaway warning could go away and come back while the app was still busy | One snapshot under 90% started the 180 s exit hold, and a new streak needs 300 s, so the hold always won | Once active, 60 s of being hot in the background again are enough (SPEC-0007 §3.6). The special case for wakes is gone: the same rule covers it |
| The first version of that fix never let go: an app used in front kept its old "background" episode, and one 5 s spike every 3 min kept a finished one (found in review, never released) | Any hot snapshot counted as "still going" | A minimum of 60 s, and coming to the front ends the episode; one test for each |
| "mediaanalysisd is weighing on your Mac" | The notification used the process name; the tray and panel use the cause dictionary | Same naming rule in all three (SPEC-0015 §3.5) |
| Sampling at full rate with the lid closed, 35 min in one night | The 30-min safety net counts awake time, and dark wakes are awake time without `didWake` | Ask CoreGraphics if the display is asleep before resuming; if so, wait another 30 min (SPEC-0004 rule 10) |
| A failed "Allow" for Downloads said "Couldn't open System Settings" | One failure line shared by four buttons | It uses the settings save error |
| "I'll try again later" with automatic checks off | One text for both cases | Second text without the promise |
| `install.sh --version 9.9.9` died in awk; the test "missing release fails" failed | The curl of macOS 27.3.1 (8.14.1) exits 0 after a 404 or a missing file when `--retry` is given (22 and 37 without it). CI runs an older macOS | Check the file and the HTTP code as well as the exit code |
| The site's demo told VoiceOver "room to spare" in "Critical", and its hover text had an extra line in "All good" | The scenes had no reasons, and the text was not split by level | Each scene carries its reason; the line follows `tray/view.rs` |
| `cpu::tests::no_leak` failed in 6 of 20 full runs of the unchanged code | It measures the whole process, and other tests allocate 1–2 MB at the same time; the limit was 1 MB | Limit of 16 MB; a real leak is about 160 MB per batch |

## Next
- Quit still fails for command-line programs that live inside an app bundle, such as
  Homebrew's Python run from a terminal: their executable is in `Contents/MacOS`, so
  the app text is shown, but macOS has no app to ask. Force quit is not offered
  either (SPEC-0014 §6). Fixed on
  [2026-12-25](2026-12-25-quit-rows-with-no-app.md).
- A load right at the runaway threshold, with dips less than 60 s apart, can still
  start and stop the warning every few minutes (SPEC-0007 §3.6, "Limit").
- The memory level turns Critical on short bursts of swap-outs while macOS reports
  normal pressure, and the panel does not say why. That is a rule change, so it goes
  through a spec first.
- Not checked on a real device: a dark wake with this build. The log should show
  `sampler: still paused (display asleep)`.
