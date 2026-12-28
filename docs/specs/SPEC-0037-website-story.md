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
do", "Install" and "Questions", which keep their content; the README and its pictures; a new
dependency.

## 3. Design

### 3.1 The story

The drawing is the "All good" glyph of the menu bar (`tray-template.svg`), about 20 times
larger, and it only ever turns into other things that Breathbar really shows.

| Scene | What the drawing does | What the page says |
| --- | --- | --- |
| `hero` | The ring breathes slowly | Is your computer out of breath? |
| `load` | Five apps fall into the ring. The level rises, the breath line has less room and gets faster. The last one, Google Chrome, brings the level to the middle: the "Under strain" glyph | Every app takes some room |
| `noise` | The ring is cut into slices, which stretch into the lines of a process list. Each app is dealt out as its processes | The answer is in here somewhere |
| `sentence` | The rows of Google Chrome light up, sink together and are the level of the ring again. Its name and its total leave the table and become words of a sentence | Low memory: Google Chrome uses 6.1 GB |
| `breathe` | Google Chrome leaves, the level drops, the breath line has room again | Close it, and breathe |
| `bar` | The ring shrinks into its place in the menu bar of the page | Then it gets out of the way |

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
   No JavaScript: the texts one below the other, with the glyphs and eight rows.
4. **Failsafe.** If the story has not started after 4 s, or fails, the page falls back to the
   layout without JavaScript.
5. **It comes to rest.** The breath runs while the reader moves and settles about 4 s after
   the last input. No frame is drawn while the page is idle, hidden or past the story.
6. **Flat.** No glow, blur, gradient, glass or shadow. This also removes the three halos of the
   old opening and the blurred menu bar.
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
| `site/src/story/processes.ts` | The made-up rows |
| `site/src/story/geometry.ts`, `tiles.ts` | Where the ring, the list and the apps are, for a window |
| `site/src/story/draw.ts`, `slices.ts` | The drawing |
| `site/src/story/wall.ts`, `words.ts` | The rows and the two words that move, which are real text |
| `site/src/story/film.ts`, `stills.ts`, `page.ts`, `story.ts` | The pinned and the still version, and the choice between them |
| `site/src/icon.ts` | Which level the header shows |

### 3.4 Alternatives considered

| Alternative | Why not |
| --- | --- |
| A video | Megabytes, one theme, text in pixels, no phone layout |
| A scroll library | A dependency for about 300 lines, and most take over the scroll |
| Keep the comparison section below the story | The same table and the same answer twice in a row |
| Start the demo at "All good", where the story ends | "Try quitting Google Chrome" is the best thing to do there, and it needs the level |

## 4. Acceptance criteria

- [ ] AC-1: Scrolling plays the six scenes and scrolling back plays them in reverse; each text
      is fully shown where its scene rests, and two texts never share the screen.
- [ ] AC-2: From 320 to 1920 px wide no text is cut, covered or under the header, and the page
      never scrolls sideways.
- [ ] AC-3: The sentence is the app's own string for the demo's data; the 38 processes add up
      to its number; no app has more in the list than in the demo.
- [ ] AC-4: With reduced motion, without JavaScript and when the script does not load, every
      text is readable.
- [ ] AC-5: The icon in the header follows the story, then the demo.
- [ ] AC-6: Resizing or rotating keeps the reader in the same scene, or at the same place
      below the story.
- [ ] AC-7: No frame is drawn when nobody moves; the page loads nothing from another site.
- [ ] AC-8: Light, dark and Windows contrast themes work.
- [ ] AC-9: What SPEC-0028 and SPEC-0036 promise still holds: the demo, the switcher, the copy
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

Filled when the implementation is complete.

## 8. Implementation log

Filled during the implementation.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-28 | Created | Owner request: the website as a scroll story |
