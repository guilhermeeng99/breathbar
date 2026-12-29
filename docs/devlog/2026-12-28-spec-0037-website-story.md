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
6. Two reviewers looked at the running page. Then: a new last scene, a calmer way from the list to
   the sentence, smooth curves, paper and large text. The drawing got a file for each of its parts.
7. A third review on 2026-12-29 found three small things, the last three rows below. Every fix has a
   test that fails without it.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| The processes of an app looked like one smeared stain when dealt out | Dozens of tiles of the same colour on top of each other | A thin outline in the colour of the page around each one: a deck of cards |
| The name and the total of Google Chrome crossed other rows and each other | Both flew straight from the table to the sentence | Beside the list they leave along their own row, and the total goes down first. On a phone they ride on their row into the ring, and leave when it is one plain shape |
| The ring's outlines and the falling apps ran through the links of the header | The header has no background while the story is on screen | The drawing is cut at the edge of the header: things come out from behind it |
| With the Tab key the focus was off the screen for a second | `scroll-behavior: smooth` also applies to focus, and the next control can be nine screens away | The Tab key turns the gliding off, a click turns it on again |
| `#install` stopped 80 px too low when the page was opened with it | The frame of the demo grew from 850 to 932 px after the browser had scrolled | The frame has its real height in the HTML, and the hover text its room on phones |
| In a Windows contrast theme the "y" of "memory" was cut | Those themes paint a box behind every line, and the lines of the title are close | No box behind the words that move; their colour is the system's text colour |
| The last scene looked empty once the ring was in the menu bar, and the thin outlines that filled it looked like another drawing | At 27 px the ring is too small to end a story that was told with a large one | The menu bar comes to the ring: the header is pulled down and enlarged, the ring settles in it, and goes up into the real header as the page scrolls on |
| From the list to the sentence too much moved at once | Grey rows, marked rows, tiles and words all left together | Each begins when the one before has gone; a test holds the order |
| The breath and the water had corners on a Retina screen | They were drawn as many short straight lines | Curves through the same points. The arcs of the icon bend the other way at once in the middle, so some of a sine is mixed in |
| The ends of the breath stood out of the ring as two knobs | Round ends, made for an icon of 27 px | Drawn large, the line runs on into the ring |
| At 1920 px the sentence almost touched the ring | The ring stood under its icon, and the longest sentence ends there | In this scene the ring takes the middle of what the sentence leaves free |
| On paper: blank pages, and texts missing | The film is nine screens tall, and its scenes lie on top of each other, see-through | Everything for the scripts is in a style sheet for screens only; paper gets the layout without JavaScript |
| After printing, the page stood six screens further down | The film is short on paper, and Chrome holds on to what it sees while it grows again | The scroll position is noted before printing and restored after it |
| Coming back up into the story, a scene that had passed long ago flashed by | No frame is drawn out of sight, so the eased position was still the old one | Out of sight, the story jumps to where the page is |
| With large text the icon was pushed out of the header, and the list showed one letter of each name | Both are laid out in the size of the text, on a phone that does not grow | The logo stands for the name, the CPU column goes, and a row is as high as its text needs |
| In short still windows the ring was a dot, or lay on the title | A still screen gave the drawing only what the text left free | It always has room above the text, and grows taller than the window if it must |
| On a phone a pale strip appeared under the amber scenes, and the list ended in half a row | The stage is `100svh` high and had the colour itself. The address bar hides on the first scroll, and the window is then higher than the stage | The colour is on the track of the film; the canvas is `100lvh` high, and the list has rows to its end. All else is still measured in `100svh`. To see it without a phone: `Emulation.setSmallViewportHeightDifferenceOverride` in Chromium |
| In wide windows the ring almost touched the text of `breathe`, with the right side empty | It stood under its icon and grew until it was 28 px from the text | From 1440 px on it moves to the right, until it has 64 to 96 px of air |
| A thin dark circle in the amber water while Google Chrome landed and left | The whole picture was painted green, then amber on top: the green showed through the soft edge of the amber | Green is painted only outside the circle that the amber has reached. They share one px, or the page would show between them |
| On small phones in the dark theme "Google Chrome" turned white on amber for a moment | The words took the colour of the marked row only down to the bottom of the ring. In a low window their row is still below it | The marked ground reaches at least to the end of the row they ride on |

## Next
- The owner reviews the running page (AC-10). Nothing is published before that.
- Try it on a real phone, in Safari and in Firefox: only Chrome was used here. How to open it on a
  phone is in the [owner checklist](../owner-checklist.md).
