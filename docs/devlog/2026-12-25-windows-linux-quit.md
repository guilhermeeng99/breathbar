# 2026-12-25 — Windows and Linux: quit, windows and icons

**Context:** the second half of
[SPEC-0032](../specs/SPEC-0032-windows-linux-processes-and-quit.md) (§3.6, §3.8 to §3.10),
step 5 of SPEC-0030. It is the only code of the port that ends programs, so a mistake here
can cost somebody their work.

## Steps
1. The part that all systems share: a request names the snapshot that was on screen, and a
   confirmation can carry a note about unsaved work. macOS sends and shows neither.
2. The list of what is never quit, as pure rules with the tables of the spec written a second
   time in the tests.
3. The windows of other programs, the request to close, and the end of a process, each as a
   thin layer over rules that run in tests on every system.
4. The icons: the shell on Windows, the icon theme of GTK on Linux.
5. Tests named `live_ci` for the CI computers. They end only programs that they started.
6. Thirteen rules changed one at a time. One change went unnoticed (the form of the alpha);
   its test is stricter now.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| If Windows or the X server did not list the windows, an app with unsaved work would have been ended (found while writing it) | An empty list meant both "has none" and "cannot say" | The failed list is an answer of its own, and then nothing is touched |
| On Windows, asking for the pid 1001 can open the process 1000 | The two lowest bits of a pid are ignored ([The Old New Thing](https://devblogs.microsoft.com/oldnewthing/20080606-00/?p=22043)) | The pid of the opened handle is compared with the one that was asked for |
| The snapshot in the page is newer than the one on the screen for some milliseconds | React has the new data before the browser draws it | The page notes the `seq` after the next frame |
| GNOME's own desktop entry was not on the list of what is never quit | The list has names of programs, and the key of such a row is the id of the entry | Ids are compared too |
| The step "Notepad asks first" would have failed on Windows 11 | Its Notepad keeps unsaved text and closes without a question | The step uses Paint |
| Ending a launcher could also end the game that had got a window and a row of its own since the first question (found in review) | A force ended every process of the first request | It ends only what was in the request **and** is still in that row |
| "Steam has closed" while Steam was running (found in review) | Only the process with the window was watched | The whole row is watched. Then the second review found three more ways to say "closed" too early; each has a test |

## Next
- The live tests passed on both CI computers once the two halves were together. No real app
  was asked to close yet.
- A Wayland window cannot be asked to close: its app gets `SIGTERM`, and the text says so.
- The steps for real computers are in [Testing a preview](../test-preview.md).
