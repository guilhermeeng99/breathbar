# SPEC-0036: Mac, Windows and Linux in the README, the website and the docs

| Field | Value |
| --- | --- |
| Status | Done |
| Milestone | M7 |
| Requirements | FR-67, FR-68, NFR-5, ADR-0005 (no telemetry) |
| Related ADRs | ADR-0011, ADR-0012 |
| Depends on | SPEC-0028 (website), SPEC-0035 (packages, guides) |
| Branch / PR | `spec/0036-three-systems` / #77 |
| Created / Done | 2026-12-26 / 2026-12-26 |

## 1. Summary

The public pages still speak only to people with a Mac. The owner asked on 2026-12-26 to
publish the preview for Windows and Linux and to say so everywhere. The website and the
README now address the three systems, and somebody with Windows or Linux finds the right
file and the right guide in one click. They also say what a preview is: not signed, not
updated by itself, not yet tried on a real computer.

This replaces one sentence of SPEC-0035 §3.8, "`README.md` and `site/` do not change until
a public release, not a pre-release, has the files".

## 2. Scope

**In scope:** the texts of `site/` and `README.md`; the part "Install" of the website for
each system; the pictures with the old headline; the address of the current preview, in one
file; a guard that keeps dead downloads off the website; the documents that say "no preview
yet"; the description of the repository on GitHub.

**Out of scope:** any change to the app or to its packages; the demo in the look of Windows
or Linux; signing and updates of those packages; a joint release (later spec); an entry in
`CHANGELOG.md`, because "Unreleased" becomes the notes of the next Mac release.

## 3. Design

### 3.1 Words

- The question is **"Is your computer out of breath?"**, on the website, in the README and
  in the pictures. "Mac" stays only where a sentence is about the Mac.
- A number or a behaviour that differs says so. The disk warns below 25 GB and 10 GB, on
  Linux below 10 GB and 3 GB ([health model](../product/health-model.md) §4). Pointing at
  the icon shows the text on the three systems, except on Linux desktops that show none.
- What the preview is, in the same words everywhere: built and tested automatically, not
  yet tried on a real computer. No page promises more.
- No page asks anybody to turn off a protection. "Run anyway" comes only with "if the file
  came from this page and the check matched", as in the guide.

### 3.2 Install, by system

The part "Install" has three blocks, `#install-mac`, `#install-windows` and
`#install-linux`, so that a link can point at each. A row of three choices above them shows
one block at a time.

- Which one is shown first: the one in the address, else the system of the visitor, read
  from the browser on the page itself and sent nowhere, else the Mac. A phone gets the Mac.
- Only the page's script hides a block. Without it (no JavaScript, or the script did not
  load) the row is hidden and the three blocks are shown, one below the other.
- The choice is a group of radio buttons, like the levels of the demo: arrow keys work, and
  the chosen one differs by its border too, not only by colour.
- Mac: as before. Windows: one button for the installer. Linux: one for the `.deb`, one for
  the AppImage. Beside them, the guide and the page with every file and its checksums.

### 3.3 The address of the preview

`site/preview.json` holds the tag and the version:

```json
{ "tag": "preview-3", "version": "1.0.1-preview.3" }
```

`render.ts` makes the four addresses from it (the page of the preview and three files) and
refuses a tag or a version of another form, or two different numbers. The README links to
`#install-windows` and `#install-linux` of the website and to the guides, never to a file,
so a new preview changes one file only.

**Order.** The files must be public before the website points at them. `site.yml` runs
`scripts/preview/check-site.sh` before it builds: the four addresses must answer, without
an account. If one does not, the job fails and the website stays as it was.
[Releasing](../process/releasing.md) §9 has the new step: publish, then change
`site/preview.json`, and only then delete the old preview.

### 3.4 README

The Mac stays first, with the one-line install as the first command
(`scripts/check-readme.sh`). Below it, "Windows and Linux (preview)", with a table: system,
download, guide. The six old anchors stay.

### 3.5 Alternatives considered

| Alternative | Why not |
| --- | --- |
| One text for each system in the whole page | Three pages to keep right; the question and the answer are the same on all |
| A link to `releases/latest` | GitHub gives the Mac's release there, and must (SPEC-0035 §3.7) |
| Asking GitHub for the newest preview when the page opens | A request to another site from every visitor (SPEC-0028 AC-6) |
| Wait for a release that is not a preview | It needs updates and the results of the first testers, who need a way to find the files |

## 4. Acceptance criteria

- [x] AC-1: The website and the README name the three systems, and no sentence says "Mac",
      "menu bar", "Finder" or "Trash" where it means every system.
- [x] AC-2: Each system has its block; the address, then the visitor's system, chooses the
      first one; an unknown system and a phone get the Mac.
- [x] AC-3: The buttons lead to the files of `site/preview.json`, whose names are those that
      `collect.sh` demands; a wrong tag or version fails the build.
- [x] AC-4: `check-site.sh` passes when the four addresses answer and fails when one does
      not; `site.yml` runs it before the build.
- [x] AC-5: The blocks for Windows and Linux say that it is a preview, not signed and not
      tried on a real computer, and lead to the check of the file.
- [x] AC-6: The page works at 375 px and 1366 px, light and dark, by keyboard, without
      JavaScript, with no console error and no horizontal scroll.
- [x] AC-7: `check-readme.sh` passes; the pictures have the new question.
- [x] AC-8: The app, `src-tauri/`, `src/` and the release files have no diff.
- [x] AC-9: After the merge the published page answers, and its four addresses too.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `site/build/render.test.ts` (allowed places of each word); README read by an independent reviewer | partly |
| AC-2 | `site/src/system.test.ts` | yes |
| AC-3 | `site/build/render.test.ts` | yes |
| AC-4 | `scripts/test-preview.sh` with a fake `curl`; `site/build/render.test.ts` for the order in `site.yml` | yes |
| AC-5 | `site/build/render.test.ts` | yes |
| AC-6 | Browser check, results in §7 | no |
| AC-7 | `scripts/check-readme.sh`; pictures looked at | partly |
| AC-8 | `git diff --stat` | no |
| AC-9 | Browser and `check-site.sh` after the merge | no |

## 6. Risks and open questions

- People who are not testers will now find the preview. The guides say what to expect, and
  the bug form takes their reports. Hiding it again is one change of the website.
- Somebody deletes the preview that the website points at: the buttons lead nowhere until
  the next change. `releasing.md` §9 has the order; nothing enforces it.

## 7. Verification

2026-12-26, on the development Mac:

| AC | Result |
| --- | --- |
| AC-1 to AC-3, AC-5 | Pass: 1,109 page tests, 19 of them new |
| AC-4 | Pass: `test-preview.sh`, 10 new cases. Run for real before the preview was public, `check-site.sh` stopped at the first address with 404 |
| AC-6 | Pass in the built-in browser (Chromium): 1366 px light, 375 px dark, page as wide as the screen with every question open; a link to `#install-linux` opens that block, a link to `#faq` keeps the chosen one; without JavaScript the three blocks show and the row does not; no console error. Links to a block, opened from outside and from inside the page, at 1366 px and 375 px: title, row of systems and download in sight. By keyboard only, at both widths, light and dark: Tab reaches the row, the arrows choose, the next Tab is the download, with a focus ring. Not tried in Safari, Firefox or on a phone |
| AC-7 | Pass: `check-readme.sh`; the four pictures rendered again |
| AC-8 | Pass: no diff |
| AC-9 | Pass, after the merge: `check-site.sh` got the four addresses, and every GitHub link of the published page answers. In a Chrome of its own: visitors with a Mac, Windows and Linux see their block; 12 of 12 direct links stop at the right place, on a laptop and a phone size. The Macs still read v1.0.1 |

## 8. Implementation log

- **Done:** the texts and the part "Install" of the website, `site/preview.json`,
  `check-site.sh`, README, pictures, and the documents that spoke of "no preview yet".
- **Problems → solutions:** `check-site.sh` first said "ok" to addresses that did not exist:
  `curl` 8.14 of macOS ends with 0 after a 404 when `--retry` is given. It now reads the
  status. `install.sh` already knew this (SPEC-0023).
- **Independent review** (four readers, then two that tried to refute them): 27 findings, 23
  confirmed, all fixed. The ones that a visitor would have felt: on GNOME one click opens a
  menu, not the panel; WebView2 of Windows sends Microsoft its own data; the notes of the
  preview sent people back to a page that will be deleted; a tester removed the log before
  sending it; and a script that does not load hid the Windows and Linux downloads.
- **Problems → solutions:** changing "Mac" to "computer" in every sentence would have been
  wrong: Linux warns about the disk at 10 GB, not 25, and some desktops show no text on hover.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-26 | Created | Owner request: publish the preview, and stop speaking only of the Mac |
