# 2026-12-28 — SPEC-0037: the website opens with a story

**Context:** the owner liked a scroll story on another project of his and asked for one here
([SPEC-0037](../specs/SPEC-0037-website-story.md)). The page explained Breathbar well, but it did
not make a stranger feel the problem.

## Steps
1. Looked for the one drawing that can tell it all: the icon. "All good" is a ring with a
   breath, "Under strain" is a half-full ring, so a ring that fills up *is* the change of level.
2. Wrote the clock first (`timeline.ts`): every value is a pure function of the scroll position.
   Then the geometry, then the drawing, then the page around it.
3. The table of the old comparison section became the middle of the story: the ring is cut into
   its lines, and the rows of Google Chrome come back as the half that is full.
4. Took pictures of every scene and of the changes between them, in eight window sizes and both
   themes, and changed what looked wrong. Most rounds were about the moments in between.
5. Tests for the clock, the geometry, the numbers and the icon in the header.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| The processes of an app looked like one smeared stain when dealt out | Dozens of tiles of the same colour on top of each other | A thin outline in the colour of the page around each one: a deck of cards |
| The name and the total of Google Chrome crossed other rows, and each other on a phone | Both flew straight from the table to the sentence | They ride on their row into the ring first; then the one with the longer way leaves first |
| The ring's outlines and the falling apps ran through the links of the header | The header has no background while the story is on screen | The drawing is cut at the edge of the header: things come out from behind it |
| With the Tab key the focus was off the screen for a second | `scroll-behavior: smooth` also applies to focus, and the next control can be nine screens away | The Tab key turns the gliding off, a click turns it on again |
| `#install` stopped 80 px too low when the page was opened with it | The frame of the demo grew from 850 to 932 px after the browser had scrolled | The frame has its real height in the HTML, and the hover text its room on phones |
| In a Windows contrast theme the "y" of "memory" was cut | Those themes paint a box behind every line, and the lines of the title are close | No box behind the words that move; their colour is the system's text colour |
| The last scene looked empty once the ring was in the menu bar | The ring leaves nothing behind | It leaves its outlines, which lead to the icon |

## Next
- The owner reviews the running page (AC-10). Nothing is published before that.
- Try it on a real phone, in Safari and in Firefox: only Chrome was used here.
