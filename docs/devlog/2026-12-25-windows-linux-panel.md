# 2026-12-25 — Windows and Linux: the icon and the panel

**Context:** [SPEC-0033](../specs/SPEC-0033-windows-linux-tray-and-panel.md), step 6 of
[SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md) §3.8.

## Steps
1. The icon, its tooltip and its menu; the panel beside the taskbar; the page per system.
2. A window for Linux desktops without a tray, which GNOME is by default.
3. `scripts/check-start.sh`: CI starts the app, closes it, clicks it and starts it again, and
   saves pictures of the screen. A second script measures ten minutes in the background.
4. An independent review, a fix with a test for each confirmed finding, and a second review.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| On the CI Windows the very first panel closed by itself after 65 ms | The focus moved from the window to the page inside it, and that looks like a click outside | A loss of focus counts only when another window is in front |
| Three checks of `check-start.sh` could not fail (found in review) | They looked for the line that asks, not for the result | They look at the result. Each was tried against a stand-in with that fault |
| A Linux desktop whose tray hangs would have held the start for 25 seconds each time (found in review) | The question to the desktop waits for the default time limit of the bus | The host itself is asked, for at most one second |
| Without a session bus a closed panel left a program that nobody could reach (found in review) | A second start finds the first one through that bus | There the close button ends the app |

## Next
- Memory on Linux is 256 MB, and the limit is 150 MB. 98 MB of it are memory of its own; the
  rest come from files or are shared. The owner decides which number counts.
- GNOME, KDE, Cinnamon, native Wayland, Windows 10 and two screens need people:
  [Testing a preview](../test-preview.md).
