# 2026-12-25 — Windows and Linux: programs and their rows

**Context:** the first half of
[SPEC-0032](../specs/SPEC-0032-windows-linux-processes-and-quit.md) (§3.2 to §3.5, §3.7),
step 5 of SPEC-0030. The other half is in
[quit, windows and icons](2026-12-25-windows-linux-quit.md).

## Steps
1. Read all processes with one call on Windows and from `/proc` on Linux, checked against
   the documented calls and against a second source on the CI computers.
2. Decide which row a process belongs to, as pure rules with whole process trees as tests.
3. An independent review of those rules, a new design for Linux, and a second review of it.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Firefox in the row of Slack, LibreOffice in the row of Files: "Quit" would have ended both (found in review) | The systemd unit of a program was taken as proof of its app, but only GNOME's own menu gives each app a unit | A unit names an app only together with a second sign. Weak evidence gives a row of its own: an extra row costs little, a wrong shared one costs a person their work |
| A test for "a game of Lutris is not in Lutris' row" passed, and the rule was wrong on Wayland (found in review) | The test gave Lutris a window that a Wayland session never shows | Every tree is tested twice: with the known windows, and with none |
| Ending Steam as a Flatpak would have ended the running game (found in the second review) | The first process of the sandbox was in Steam's row, and everything in the sandbox ends with it | What holds up other programs is in the system row and ends by itself |
| All programs in Python were one row, "python3.12" | The key was the path of the interpreter | The name of the script, else one row per process tree |

## Next
- The trees come from source code and documentation, not from running desktops. The boxes
  "Apps and names", "Opened by another app" and "Games" in
  [Testing a preview](../test-preview.md) are the real test.
