import { describe, expect, it } from "vitest";
import { type Box, buildGeometry, INNER, OUTER, type Pose, poseAt, type Rect, risenAt } from "./geometry";
import { PROCESSES } from "./processes";
import { isCulprit, isList, type Slice, sliceAt } from "./slices";
import { FALLING, placeTiles, type Tile, waterAt } from "./tiles";
import { FILM_END, hushedAt, SCENES, spokenAt } from "./timeline";
import { SPEAKER } from "./wall";
import { groundOf } from "./words";

const HEADER = 48;

/** The texts as the style sheet places them: beside the drawing, or below it. */
function boxOf(width: number, height: number, stacked: boolean): Box {
  const gutter = Math.max(20, (width - 1120) / 2);
  const middle = (share: number, left = gutter): Rect => ({
    left,
    right: left + (width - gutter * 2) * share,
    top: height * 0.3,
    bottom: height * 0.7,
  });
  const below = (tall: number): Rect => ({ left: gutter, right: width - gutter, top: height - tall, bottom: height - 28 });
  const text: Box["text"] = stacked
    ? {
        hero: below(height * 0.5),
        load: below(200),
        noise: { left: gutter, right: width - gutter, top: HEADER + 24, bottom: HEADER + 230 },
        sentence: below(260),
        breathe: below(200),
        bar: below(200),
      }
    : {
        hero: middle(0.5),
        load: middle(0.36, width - gutter - (width - gutter * 2) * 0.36),
        noise: middle(0.32),
        sentence: middle(0.55),
        breathe: middle(0.51),
        // The menu bar crosses the whole window: here the text is below it.
        bar: { left: gutter, right: width - gutter, top: Math.max(HEADER * 2 + 40, height * 0.5), bottom: height * 0.91 },
      };
  const x = stacked ? width - 32 : gutter + (width - gutter * 2) * 0.82;
  return { width, height, reach: height, header: HEADER, stacked, rem: 16, icon: { x, y: HEADER / 2, size: 22 }, text };
}

const WINDOWS = [
  [1920, 1080, false],
  [1728, 1000, false],
  [1440, 900, false],
  [1024, 768, false],
  [844, 390, false],
  [768, 1024, true],
  [390, 844, true],
  [360, 740, true],
] as const;

const touches = (pose: Pose, r: Rect) => {
  const x = Math.max(r.left, Math.min(pose.x, r.right));
  const y = Math.max(r.top, Math.min(pose.y, r.bottom));
  return Math.hypot(pose.x - x, pose.y - y) < OUTER * pose.unit;
};

describe.each(WINDOWS)("the drawing at %i x %i (SPEC-0037 AC-2)", (width, height, stacked) => {
  const box = boxOf(width, height, stacked);
  const g = buildGeometry(box);

  it.each(["hero", "load", "sentence", "breathe"] as const)("keeps %s clear of its text, the header and the edges", (id) => {
    const pose = poseAt(g, SCENES[id].rest, 0, { x: 0, y: 0, unit: 1 });
    const outer = OUTER * pose.unit;
    expect(outer).toBeGreaterThan(24);
    expect(touches(pose, box.text[id])).toBe(false);
    expect(pose.y - outer).toBeGreaterThan(HEADER);
    expect(pose.y + outer).toBeLessThan(height);
    expect(pose.x - outer).toBeGreaterThan(0);
    expect(pose.x + outer).toBeLessThan(width);
  });

  it("ends large, in the middle of a menu bar, between plain neighbours", () => {
    const { strip } = g;
    const pose = poseAt(g, FILM_END, 0, { x: 0, y: 0, unit: 1 });
    const outer = OUTER * pose.unit;
    expect(outer * 2).toBeGreaterThan(height < 500 ? 48 : 70);
    expect(pose.x).toBeCloseTo(strip.ring);
    expect(pose.y - outer).toBeGreaterThan(HEADER);
    expect(pose.y + outer).toBeLessThan(strip.bottom);
    expect(strip.bottom + HEADER).toBeLessThan(box.text.bar.top);
    // Two on its right, one on its left, all inside the window and none in the ring.
    expect(strip.wifi - strip.outer * 0.65).toBeGreaterThan(0);
    expect(strip.wifi + strip.outer * 0.65).toBeLessThan(pose.x - outer);
    expect(strip.battery - strip.outer * 0.8).toBeGreaterThan(pose.x + outer);
    expect(strip.battery + strip.outer * 0.8).toBeLessThan(strip.clock - strip.outer * 2);
    expect(strip.clock).toBeLessThan(width);
  });

  it("lands as the icon in the header, once the menu bar has scrolled into it", () => {
    const { icon } = box;
    const away = g.strip.bottom - HEADER;
    const pose = poseAt(g, FILM_END, away, { x: 0, y: 0, unit: 1 });
    expect(risenAt(g, away)).toBe(1);
    expect(pose.x).toBeCloseTo(icon.x);
    // Measured on the stage, which has scrolled away by that much.
    expect(pose.y - away).toBeCloseTo(icon.y);
    expect(pose.unit).toBeCloseTo(icon.size / 44);
  });

  it("stays below the links of the header until it is at the side of its icon", () => {
    const away = g.strip.bottom - HEADER;
    for (let k = 0; k <= 1; k += 0.02) {
      const pose = poseAt(g, FILM_END, away * k, { x: 0, y: 0, unit: 1 });
      const outer = OUTER * pose.unit;
      if (Math.abs(pose.x - box.icon.x) > box.icon.size / 2) {
        expect(pose.y - away * k - outer, `k = ${k}`).toBeGreaterThan(HEADER);
      }
    }
  });

  it("changes place unseen: only while the ring is a list", () => {
    const a: Pose = { x: 0, y: 0, unit: 1 };
    const b: Pose = { x: 0, y: 0, unit: 1 };
    for (let s = 0; s < FILM_END; s += 0.01) {
      poseAt(g, s, 0, a);
      poseAt(g, s + 0.01, 0, b);
      if (!isList(s)) expect(Math.abs(b.unit / a.unit - 1), `s = ${s}`).toBeLessThan(0.12);
    }
  });

  it("fills the window with the list, beside or below its text", () => {
    const { wall } = g;
    expect(wall.count % 2).toBe(0);
    expect(wall.count).toBeLessThanOrEqual(PROCESSES.length);
    if (stacked) expect(wall.top - wall.pitch).toBeGreaterThanOrEqual(box.text.noise.bottom);
    else expect(wall.textLeft).toBeGreaterThan(box.text.noise.right);
  });

  it("takes the list to the end of a screen without its address bar, and moves nothing else", () => {
    const taller = buildGeometry({ ...box, reach: height + 90 });
    for (const { reach, wall } of [g, taller]) {
      expect(wall.top + wall.count * wall.pitch).toBeGreaterThanOrEqual(Math.min(reach, wall.top + PROCESSES.length * wall.pitch));
    }
    expect(taller.wall.count).toBeGreaterThan(g.wall.count);
    expect({ ...taller.wall, count: 0, opening: 0, closing: 0 }).toEqual({ ...g.wall, count: 0, opening: 0, closing: 0 });
    expect([taller.poses, taller.strip, taller.icon]).toEqual([g.poses, g.strip, g.icon]);
  });

  it("gives the list a row of its own for text of any size", () => {
    const large = buildGeometry({ ...box, rem: 32 });
    expect(large.wall.pitch).toBeGreaterThanOrEqual(48);
    expect(large.wall.count % 2).toBe(0);
  });

  it("cuts the whole ring into slices without a hole", () => {
    const pose = poseAt(g, SCENES.load.rest, 0, { x: 0, y: 0, unit: 1 });
    const slices = rows(g).map((row) => cut(g, pose, 2.7, row));
    expect(covers(slices)).toEqual([-OUTER, OUTER]);
  });

  it("fills its lower half with the rows of the app to blame, and with no other", () => {
    const pose = poseAt(g, SCENES.sentence.rest, 0, { x: 0, y: 0, unit: 1 });
    const slices = rows(g).filter(isCulprit).map((row) => cut(g, pose, CLOSED, row));
    expect(covers(slices)).toEqual([0, OUTER]);
    // The last thing the list does is to be the water, exactly where the water is drawn next.
    expect(slices.every(({ open }) => open < 0.001)).toBe(true);
    for (const row of rows(g)) {
      if (!isCulprit(row)) expect(hushedAt(CLOSED), `row ${row}`).toBe(1);
    }
  });

  it("brings the bars back narrow, clear of the words that wait beside them", () => {
    if (stacked) return;
    for (let s = 4.7; s < CLOSED; s += 0.02) {
      const pose = poseAt(g, s, 0, { x: 0, y: 0, unit: 1 });
      for (const row of rows(g).filter(isCulprit)) {
        const { wide, top, bottom } = cut(g, pose, s, row);
        const ring = pose.x - OUTER * pose.unit;
        const left = ring + (g.wall.left - ring) * wide;
        const { sentence } = box.text;
        // The two words are in the middle of the text by then, and as wide as it is.
        if (s > 4.86 && bottom > sentence.top && top < sentence.bottom) expect(left, `s = ${s}`).toBeGreaterThan(sentence.right);
      }
    }
  });
});

it.each([[1920, 1080], [1728, 1000], [1440, 900]])("leaves air between the sentence and the ring at %i x %i", (width, height) => {
  const box = boxOf(width, height, false);
  const pose = poseAt(buildGeometry(box), SCENES.sentence.rest, 0, { x: 0, y: 0, unit: 1 });
  const air = pose.x - OUTER * pose.unit - box.text.sentence.right;
  expect(air).toBeGreaterThanOrEqual(width >= 1728 ? 80 : 60);
  // As much on its other side: it stands in the middle of what the sentence leaves free.
  expect(width - pose.x - OUTER * pose.unit).toBeCloseTo(air);
});

// The ring stood 28 px from this text in every window, however much of the page was empty behind it.
it.each([[2560, 1440], [1920, 1080], [1728, 1000], [1600, 900], [1536, 864], [1512, 858]])("leaves air between the text of breathe and the ring at %i x %i", (width, height) => {
  const box = boxOf(width, height, false);
  const pose = poseAt(buildGeometry(box), SCENES.breathe.rest, 0, { x: 0, y: 0, unit: 1 });
  const air = pose.x - OUTER * pose.unit - box.text.breathe.right;
  expect(air).toBeGreaterThanOrEqual(width >= 1728 ? 80 : 64 - 1e-6);
  expect(width - pose.x - OUTER * pose.unit).toBeGreaterThanOrEqual(air - 1e-6);
});

it.each([[1440, 900], [1280, 720], [1024, 768]])("keeps the ring of breathe under its icon at %i x %i", (width, height) => {
  const box = boxOf(width, height, false);
  expect(buildGeometry(box).poses.breathe.x).toBeCloseTo(box.icon.x);
});

/** The last moment at which the ring is still a list. */
const CLOSED = 5.0199;

const rows = (g: ReturnType<typeof buildGeometry>) => Array.from({ length: g.wall.count }, (_, row) => row);

/** What slices cover together, if there is no hole and no overlap between them. */
function covers(slices: Slice[]): (number | undefined)[] {
  const sorted = [...slices].sort((a, b) => a.from - b.from);
  sorted.slice(1).forEach((slice, i) => expect(slice.from).toBeCloseTo(sorted[i]?.to ?? NaN, 4));
  return [sorted[0]?.from, sorted.at(-1)?.to].map((edge) => Number(edge?.toFixed(3)));
}

function cut(g: ReturnType<typeof buildGeometry>, pose: Pose, s: number, row: number): Slice {
  return sliceAt(g, pose, s, row, { open: 0, wide: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 });
}

describe("the apps in the ring (SPEC-0037 §3.1)", () => {
  const at = (s: number) => {
    const tiles: Tile[] = [];
    placeTiles(s, 2, tiles);
    return tiles;
  };

  it("have room for all of them under the water, side by side", () => {
    const tiles = at(SCENES.load.rest);
    expect(tiles).toHaveLength(FALLING.length);
    for (const { key, x, y, size } of tiles) {
      const corner = Math.hypot(Math.abs(x) + size / 2, y + size / 2);
      expect(corner, key).toBeLessThanOrEqual(1);
      expect(y - size / 2, key).toBeGreaterThan(waterAt(SCENES.load.rest));
    }
    const row = [...tiles].sort((a, b) => a.x - b.x);
    row.slice(1).forEach((tile, i) => {
      const left = row[i];
      expect(tile.x - tile.size / 2).toBeGreaterThan((left?.x ?? 0) + (left?.size ?? 0) / 2);
    });
  });

  it("have the size of their memory: the largest is the one to blame", () => {
    const sizes = Object.fromEntries(at(0).map(({ key, size }) => [key, size]));
    // 6.1 GB and 1.7 GB, as areas.
    expect(((sizes.chrome ?? 0) / (sizes.slack ?? 1)) ** 2).toBeCloseTo(6.1 / 1.7, 3);
  });

  it("begin above the screen", () => {
    for (const { key, y, size } of at(0)) expect(y + size / 2, key).toBeLessThan(-2);
    expect(INNER).toBeLessThan(OUTER);
  });
});

describe("the words that ride on the marked row (SPEC-0037 AC-2)", () => {
  it.each([
    [390, 844],
    [360, 740],
    [375, 667],
    [360, 650],
    [360, 640],
  ])("are on the marked ground until they leave it, at %i x %i", (width, height) => {
    const g = buildGeometry(boxOf(width, height, true));
    for (let s = 4.3; spokenAt(s, true) === 0; s += 0.01) {
      const pose = poseAt(g, s, 0, { x: 0, y: 0, unit: 1 });
      const { top, bottom } = cut(g, pose, s, SPEAKER);
      expect((top + bottom) / 2, `s ${s.toFixed(2)}`).toBeLessThan(groundOf(g, pose, bottom).y);
    }
  });
});
