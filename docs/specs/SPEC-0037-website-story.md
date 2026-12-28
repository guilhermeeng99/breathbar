# SPEC-0037: The website opens with a story

| Field | Value |
| --- | --- |
| Status | Draft: built at the owner's request, waiting for his review of the running page |
| Milestone | Post-M6 polish |
| Requirements | NFR-5 (shape + colour), ADR-0005 (no telemetry) |
| Related ADRs | ADR-0005 |
| Depends on | SPEC-0027 (icon), SPEC-0028 (website), SPEC-0036 (three systems) |
| Branch / PR | `spec/0037-website-story` / not opened |
| Created / Done | 2026-12-28 / – |

## 1. Summary

The website explains Breathbar well to somebody who already wants it. It does not yet make
a stranger feel the problem. The opening becomes a short story told by the icon itself: one
ring and one breath line, drawn big, that change shape while the page scrolls. The story ends
where the app lives, in the menu bar at the top of the page, and hands over to the live panel.

The owner asked for this on 2026-12-28, after the same work on another project of his. He
reviews the running page; until then this spec is not approved.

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
| `noise` | The ring is cut into slices, which stretch into the lines of a process list. Each app is dealt out as its processes | The answer is in here somewhere |
| `sentence` | The rows of Google Chrome light up, sink together and are the level of the ring again. Its name and its total, still counting, leave the table and become words of a sentence | Low memory: Google Chrome uses 6.1 GB |
| `breathe` | Google Chrome leaves, the level drops, the breath line has room again | Close it, and breathe |
| `bar` | The ring shrinks into its place in the menu bar of the page. Outlines of it stay behind and lead to the icon | Then it gets out of the way |

After it: "Now try it yourself" with the live panel, then the other sections.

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
   system setting that changes later changes the layout too, at the same scene.
4. **Failsafe.** If the story has not started after 4 s, or fails, the page falls back to the
   layout without JavaScript.
5. **It comes to rest.** The breath runs while the reader moves and settles about 4 s after
   the last input. No frame is drawn while the page is idle, hidden or past the story.
6. **Flat.** No glow, blur, gradient or glass; the only shadow is that of the real panel. This
   also removes the three halos of the old opening and the blurred menu bar.
7. **True numbers.** The sentence, the level and the amounts are those of the demo's scene
   "Under strain" (`scenes.ts`): 38 processes that add up to 6.1 GB. The level turns with the
   same rule as the demo. The app waits 3 minutes before it calls a level clear
   ([health model](../product/health-model.md)), and the page says so.
8. **One icon, one level.** The icon in the header shows the level of the story while the story
   is on screen, and the level of the demo after it.

### 3.3 Files

| Path | Role |
| --- | --- |
| `site/src/story/timeline.ts` | When everything happens: pure functions of the scroll position |
| `site/src/story/processes.ts` | The made-up rows; `render.ts` puts them into the page |
| `site/src/story/geometry.ts`, `tiles.ts` | Where the ring, the list and the apps are, for a window |
| `site/src/story/draw.ts`, `slices.ts`, `palette.ts` | The drawing, on one canvas, in the colours of the style sheet |
| `site/src/story/wall.ts`, `words.ts` | The rows and the two words that move, which are real text |
| `site/src/story/film.ts`, `stills.ts`, `page.ts`, `story.ts` | The pinned and the still version, and the choice between them |
| `site/src/icon.ts` | Which level the header shows |
| `site/src/story.css`, `try.css` | The three layouts; the section with the demo. They replace `hero.css` |
| `site/src/escape.ts` | Moved out of `render.ts`, for the rows |

### 3.4 Alternatives considered

| Alternative | Why not |
| --- | --- |
| A video | Megabytes, one theme, text in pixels, no phone layout |
| A scroll library | A dependency for the smallest part of the work, and most take over the scroll |
| Keep the comparison section below the story | The same table and the same answer twice in a row |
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
- [ ] AC-10: The owner has seen the running page and accepts it.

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

## 6. Risks and open questions

- The demo is no longer the first thing on the page. The menu bar, the button "Install" and the
  skip link reach the rest without the story.
- Not tried in Safari or Firefox, nor on a real phone.

## 7. Verification

2026-12-28, on `site:build`, in Playwright's Chromium (headless), by a script kept outside
the repository: 81 of 81 checks passed. Not automated in CI.

| AC | Result |
| --- | --- |
| AC-1 | Unit tests pass. Pictures every 0.25 screens at 1440 x 900, and of the changes at 390 x 844 |
| AC-2 | Unit tests at 7 sizes; the texts fit at 21 sizes from 320 x 256 to 1920 x 1080, with no sideways scroll |
| AC-3 | Unit tests pass |
| AC-4 | Pictures with reduced motion and without JavaScript; with the script blocked, the plain page is back after 4 s |
| AC-5 | Unit tests; in the browser: good, strain, strain, strain, good, good, then the level of the demo |
| AC-6 | 25 changes of size, there and back; reading below the story survives too |
| AC-7 | No frame after 8.5 s without input; no request to another host. One frame costs 0.2 ms, 0.6 ms at most |
| AC-8 | Pictures of both themes and of a light and a dark contrast theme. Text contrast is at least 6.0 : 1 |
| AC-9 | Tests pass; in the browser: the switcher, quitting Google Chrome, the copy button, the three systems, `#how`, `#install`, `#install-windows` and `#faq` |
| AC-10 | Open |

## 8. Implementation log

- 2026-12-28: built and checked by the agent. Problems and solutions are in the
  [devlog](../devlog/2026-12-28-spec-0037-website-story.md).
- Removed with the comparison section: "What a process list shows you", "What Breathbar tells
  you" and "and 412 more". New: the texts of `load`, `noise`, `breathe`, `bar` and `try` in
  `copy.json`, and more made-up rows. The sentence that names the three systems moved from "How
  it works" to the scene `bar`.
- "Install" in the header now also shows on phones, because the story puts nine screens
  before that section.
- `site/public/og.png`, `panel.png` and the README pictures were not rendered again.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-28 | Created | Owner request: the website as a scroll story |
| 2026-12-28 | §2: no changelog entry. §3.1: the outlines, and a shorter title for `load`. §3.2: the layout also follows a changed setting. §3.3: files as built | Found while building |
