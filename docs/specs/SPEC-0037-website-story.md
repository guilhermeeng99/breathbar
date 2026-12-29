# SPEC-0037: The website opens with a story

| Field | Value |
| --- | --- |
| Status | Done |
| Milestone | Post-M6 polish |
| Requirements | NFR-5 (shape + colour), ADR-0005 (no telemetry) |
| Related ADRs | ADR-0005 |
| Depends on | SPEC-0027 (icon), SPEC-0028 (website), SPEC-0036 (three systems) |
| Branch / PR | `spec/0037-website-story` / #84 |
| Created / Done | 2026-12-28 / 2026-12-29 |

## 1. Summary

The website explains Breathbar well to somebody who already wants it. It does not yet make
a stranger feel the problem. The opening becomes a short story told by the icon itself: one
ring and one breath line, drawn big, that change shape while the page scrolls. The story ends
where the app lives, in the menu bar at the top of the page, and hands over to the live panel.

The owner asked for this on 2026-12-28, after the same work on another project of his. He
saw the running page and approved it on 2026-12-29.

## 2. Scope

**In scope:** the opening of `site/`; the words that move or change because of it; tests; the
notes in SPEC-0028.

**Out of scope:** any change to the app; the demo panel, "How it works", "What it will never
do", "Install" and "Questions", which keep their content; the README; the pictures, where
the question and the panel are still those of the page; a new dependency; an entry in
`CHANGELOG.md`, because "Unreleased" becomes the notes of the next Mac release (as in
[SPEC-0036](SPEC-0036-three-systems-in-public.md)).

## 3. Design

### 3.1 The story

The drawing is the "All good" glyph of the menu bar (`tray-template.svg`), about 20 times
larger, and it only ever turns into other things that Breathbar really shows.

| Scene | What the drawing does | What the page says |
| --- | --- | --- |
| `hero` | The ring breathes slowly | Is your computer out of breath? |
| `load` | Five apps fall into the ring. The level rises, the breath line has less room and gets faster. The last one, Google Chrome, brings the level to the middle: the "Under strain" glyph | Every app takes room |
| `noise` | The ring is cut into slices, which stretch into the lines of a process list. Each app slides over to its first row and is dealt out from there as its processes | The answer is in here somewhere |
| `sentence` | One thing at a time. The rows of Google Chrome light up; every other row goes. The name and the total, still counting, leave for the sentence. The marked rows sink together into the lower half of the ring, and the ring closes over them around one app | Low memory: Google Chrome uses 6.1 GB |
| `breathe` | Google Chrome leaves, the level drops, the breath line has room again | Close it, and breathe |
| `bar` | The header of the page is pulled down until it is a drawing: a large piece of a menu bar. The ring settles in it, up to 156 px wide, between a wireless signal, a battery and the time | Then it gets out of the way. The button "Install Breathbar" and the line about systems, as in `hero` |

After it the page scrolls on: the large menu bar goes up behind the header, the ring shrinks with
it and lands as the icon in the header, and "Now try it yourself" with the live panel comes in from
below. Then the other sections.

The neighbours of the ring are plain shapes that belong to no system, with the time 9:41.

The old section "You shouldn't have to read a table" is not repeated below the story: its
words, its made-up rows and its answer are the scenes `noise` and `sentence`.

### 3.2 Rules

1. **Native scroll.** Nothing intercepts the wheel, the trackpad or touch. The picture is a
   function of the scroll position, so scrolling back plays it in reverse.
2. **All text is in the HTML**, as in SPEC-0028 §3.2. The drawing is decoration
   (`aria-hidden`), also the process rows: they are meant to be too many.
3. **Three layouts, one markup.** `html.motion`: one pinned stage. `html.js` without `motion`
   (reduced motion, or a window where a text would not fit): one still screen for each scene.
   No JavaScript: the texts one below the other, with the glyphs and eight rows. A window or a
   system setting that changes later changes the layout too, at the same scene. On paper the page
   has the layout without JavaScript, and printing leaves the reader where they were.
4. **Failsafe.** If the story has not started after 4 s, or fails, the page falls back to the
   layout without JavaScript.
5. **It comes to rest.** The breath runs while the reader moves and settles about 4 s after
   the last input. No frame is drawn while the page is idle, hidden or past the story.
6. **Flat, with smooth edges.** No glow, blur, gradient or glass; the only shadow is that of the
   real panel. This also removes the three halos of the old opening and the blurred menu bar. The
   breath and the water are curves, not many short lines, so they are smooth at any size and pixel
   density. Drawn large, the breath runs into the ring; in the icon it ends inside it, as in the
   app. While the level changes, each colour is painted only where the other is not.
7. **True numbers.** The sentence, the level and the amounts are those of the demo's scene
   "Under strain" (`scenes.ts`): 38 processes that add up to 6.1 GB. The level turns with the
   same rule as the demo. The app waits 3 minutes before it calls a level clear
   ([health model](../product/health-model.md)), and the page says so.
8. **One icon, one level.** The icon in the header shows the level of the story while the story
   is on screen, and the level of the demo once the stage has scrolled away by 40 % of its height.
   It leaves the header while the ring is large in the last scene, so there are never two.
9. **To the end of a phone's screen.** Texts, drawing and scroll positions are measured in the
   smallest height of the window (`100svh`), so nothing moves when a phone hides its address bar.
   The colour of the page and the process list go on to the end of the largest (`100lvh`).

### 3.3 Files

| Path | Role |
| --- | --- |
| `site/src/story/timeline.ts` | When everything happens: pure functions of the scroll position |
| `site/src/story/processes.ts` | The made-up rows; `render.ts` puts them into the page |
| `site/src/story/geometry.ts`, `tiles.ts` | Where the ring, the list, the apps and the large menu bar are, for a window |
| `site/src/story/draw.ts` | One moment of the story, on one canvas |
| `site/src/story/glyph.ts`, `slices.ts`, `apps.ts`, `menubar.ts`, `palette.ts` | Its parts: the ring with the breath and the water, the ring as a list, the apps, the large menu bar, and the colours of the style sheet |
| `site/src/story/wall.ts`, `words.ts` | The rows and the two words that move, which are real text |
| `site/src/story/film.ts`, `stills.ts`, `page.ts`, `story.ts` | The pinned and the still version, and the choice between them |
| `site/src/icon.ts` | Which level the header shows |
| `site/src/story.css`, `story-screen.css` | The layout without JavaScript, also for paper; the two layouts with it, for screens only. They replace `hero.css` |
| `site/src/try.css` | The section with the demo |
| `site/src/escape.ts` | Moved out of `render.ts`, for the rows |
| `site/public/old/` | The page as it was before this spec, kept to look back at: <https://guilhermeeng99.github.io/breathbar/old/>. Finished output, built from `5e61a7a` with `/breathbar/old/` as its base, so later changes to `site/` or to the app do not touch it. No link leads to it, and search engines are asked to leave it out |

### 3.4 Alternatives considered

| Alternative | Why not |
| --- | --- |
| A video | Megabytes, one theme, text in pixels, no phone layout |
| A scroll library | A dependency for the smallest part of the work, and most take over the scroll |
| Keep the comparison section below the story | The same table and the same answer twice in a row |
| End with thin outlines of the ring that lead up to the icon (the first version) | They looked like another drawing, and did not say "it lives up there" at a glance |
| Start the demo at "All good", where the story ends | "Try quitting Google Chrome" is the best thing to do there, and it needs the level |

## 4. Acceptance criteria

- [x] AC-1: Scrolling plays the six scenes and scrolling back plays them in reverse; each text
      is fully shown where its scene rests, and two texts never share the screen.
- [x] AC-2: From 320 to 1920 px wide no text is cut, covered or under the header, and the page
      never scrolls sideways.
- [x] AC-3: The sentence is the app's own string for the demo's data; the 38 processes add up
      to its number; no app has more in the list than in the demo.
- [x] AC-4: With reduced motion, without JavaScript and when the script does not load, every
      text is readable.
- [x] AC-5: The icon in the header follows the story, then the demo.
- [x] AC-6: Resizing or rotating keeps the reader in the same scene, or at the same place
      below the story.
- [x] AC-7: No frame is drawn when nobody moves; the page loads nothing from another site.
- [x] AC-8: Light, dark and Windows contrast themes work.
- [x] AC-9: What SPEC-0028 and SPEC-0036 promise still holds: the demo, the switcher, the copy
      button, the three systems and links to them.
- [x] AC-10: The owner has seen the running page and accepts it.
- [x] AC-11: The story ends with the install button and the line about systems, the same as at
      the top.
- [x] AC-12: With the browser's text at twice the size no text is cut, and the icon in the header
      stays on the screen.
- [x] AC-13: On paper every text of the story is there, one below the other.
- [x] AC-14: When a phone has hidden its address bar, no scene shows a strip of another colour or a
      cut row above the end of the screen, and nothing has moved.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `site/src/story/timeline.test.ts`; pictures of every scene | partly |
| AC-2 | `site/src/story/geometry.test.ts`; browser script at 21 window sizes | partly |
| AC-3 | `site/src/story/processes.test.ts` | yes |
| AC-4, AC-6, AC-7, AC-8 | Browser script and pictures | no |
| AC-5 | `site/src/icon.test.ts`; browser | partly |
| AC-9 | `site/build/render.test.ts`, `site/src/demo/*.test.ts`, `system.test.ts`; browser | partly |
| AC-10 | Owner | no |
| AC-11 | `site/build/render.test.ts` | yes |
| AC-12, AC-13 | Browser script, pictures and a PDF; `render.test.ts` for the style sheet of the screen | partly |
| AC-14 | `geometry.test.ts`, `timeline.test.ts`; pictures from Chromium with an address bar of 90 px that has hidden | partly |

## 6. Risks and open questions

- The demo is no longer the first thing on the page. The menu bar, the button "Install" and the
  skip link reach the rest without the story.
- Not tried in Safari or Firefox, nor on a real phone. AC-14 was seen in Chromium, which can
  pretend that an address bar has hidden.
- "Install Breathbar" is on the page twice, in two scenes that are never on the screen together.

## 7. Verification

2026-12-28, and again on 2026-12-29 after the third review, on `site:build`, in Playwright's
Chromium (headless), by a script kept outside the repository: 85 of 85 checks passed. Not
automated in CI.

| AC | Result |
| --- | --- |
| AC-1 | Unit tests pass. Pictures at 1440 x 900 and 390 x 844: every scene, and every 0.05 to 0.1 screens of the changes |
| AC-2 | Unit tests at 8 sizes; the sentence and the ring are 94 px apart at 1920 px and 77 px at 1440 px, the text of `breathe` and the ring 98 px at 1920 px, 66 px at 1536 px and 30 px at 1440 px, where the ring fills the page; the texts fit at 21 sizes from 320 x 256 to 1920 x 1080, with no sideways scroll |
| AC-3 | Unit tests pass |
| AC-4 | Pictures with reduced motion and without JavaScript; with the script blocked, the plain page is back after 4 s |
| AC-5 | Unit tests; in the browser: good, strain, strain, strain, good, good, then the level of the demo |
| AC-6 | 25 changes of size, there and back; reading below the story survives too |
| AC-7 | No frame after 8.5 s without input; no request to another host. The scripts of one frame take 0.3 ms on average in the busiest part |
| AC-8 | Pictures of both themes and of a light and a dark contrast theme. Text contrast is at least 6.0 : 1 |
| AC-9 | Tests pass; in the browser: the switcher, quitting Google Chrome, the copy button, the three systems, `#how`, `#install`, `#install-windows` and `#faq` |
| AC-10 | Seen in his Chrome on 2026-12-29 and accepted |
| AC-11 | Unit test passes; seen at 9 sizes |
| AC-12 | At 320 to 1024 px wide with text of 16, 20, 24 and 32 px: no sideways scroll, the icon is inside the window |
| AC-13 | A PDF made from the middle of the story: 8 pages for the whole page, every text there, and the reader still at the same scene |
| AC-14 | Unit tests; at 390 x 844 with 90 px of hidden address bar, every rest and 12 other moments, in both themes |

## 8. Implementation log

- 2026-12-28: built and checked by the agent. Problems and solutions are in the
  [devlog](../devlog/2026-12-28-spec-0037-website-story.md).
- Removed with the comparison section: "What a process list shows you", "What Breathbar tells
  you" and "and 412 more". New: the texts of `load`, `noise`, `breathe`, `bar` and `try` in
  `copy.json`, and more made-up rows. The sentence that names the three systems moved from "How
  it works" to the scene `bar`.
- "Install" in the header now also shows on phones, because the story puts nine screens
  before that section.
- After two reviews the same day: a new last scene, a calmer way from the list to the sentence,
  curves instead of short lines, more air beside the sentence, a layout for paper, and room for
  large text. No word changed; the button and the line about systems are used twice.
- After a third review: the end of a phone's screen (§3.2, rule 9), air beside the text of `breathe`
  in windows wider than 1440 px, and no thin line in the ring while its colour changes. No word, no
  other scene and no timing changed.
- `site/public/og.png`, `panel.png` and the README pictures were not rendered again.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-28 | Created | Owner request: the website as a scroll story |
| 2026-12-28 | §2: no changelog entry. §3.1: the outlines, and a shorter title for `load`. §3.2: the layout also follows a changed setting. §3.3: files as built | Found while building |
| 2026-12-28 | §3.1: the last scene is a large menu bar with the install button, without outlines; `noise` and `sentence` one thing at a time. §3.2: paper, curves, when the icon changes. §3.3: files. AC-11 to AC-13 | Two reviews of the running page |
| 2026-12-29 | §3.2: rule 9, and one colour at a time in rule 6. AC-14 | Third review of the running page |
| 2026-12-29 | Approved and done, no change to the page | The owner saw the running page (AC-10) |
| 2026-12-29 | §3.3: `site/public/old/`, the page before the story | Owner request: to compare the two later |
