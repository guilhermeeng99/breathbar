# 2026-12-26 — SPEC-0036: the three systems in public

**Context:** the port was merged ([SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md)
to [SPEC-0035](../specs/SPEC-0035-windows-linux-packages.md)), but the README and the website
still asked "Is your Mac out of breath?". The owner wants the preview public and named there
([SPEC-0036](../specs/SPEC-0036-three-systems-in-public.md)).

## Steps
1. Read every sentence of the website, the README and the guides for what is true on the
   three systems, against the health model and SPEC-0033.
2. One block for each system in "Install", with an address of its own, so that a friend gets
   one link.
3. The current preview in one file, `site/preview.json`, and a guard before the website is
   published.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| The new guard said "ok" to four downloads that did not exist yet | `curl` 8.14 of macOS ends with 0 after a 404 when `--retry` is given, also with `--fail` | The guard reads the HTTP status, with its own three tries. `scripts/install.sh` already did the same |
| "The disk drops below 25 GB" is false on Linux | Linux has its own levels, 10 GB and 3 GB | Both numbers are in the text |
| A link to `#install-windows` did not scroll there | The browser looks for the block while it is still hidden | The page chooses the block, then scrolls to it; a margin keeps the title and the row of systems in sight |
| The three blocks were hidden by "this browser has JavaScript", so a script that failed to load hid the Windows and Linux downloads (found in review) | The rule asked the browser, not the script | Only the script marks the page, and only that mark hides a block |
| A measurement said that links did not scroll | The pane of the app was in the background, and browsers stop smooth scrolling there; the published page "failed" the same way | Measured in a Chrome of its own, one window in front for each link |

## Next
- The owner published `preview-3` at 17:15 UTC
  ([releasing.md §9](../process/releasing.md#9-previews-for-windows-and-linux-owner)); this
  change was merged at 18:02 UTC, and the website shows the downloads. The description and
  topics of the repository name the three systems too.
- Friends test with [Testing a preview](../test-preview.md).
