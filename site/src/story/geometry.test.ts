import { describe, expect, it } from "vitest";
import { type Box, buildGeometry, INNER, OUTER, type Pose, poseAt, type Rect } from "./geometry";
import { PROCESSES } from "./processes";
import { isCulprit, isList, type Slice, sliceAt } from "./slices";
import { FALLING, placeTiles, type Tile, waterAt } from "./tiles";
import { FILM_END, SCENES } from "./timeline";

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
        breathe: middle(0.48),
        bar: middle(0.48),
      };
  const x = stacked ? width - 32 : gutter + (width - gutter * 2) * 0.82;
  return { width, height, header: HEADER, stacked, icon: { x, y: HEADER / 2, size: 22 }, text };
}

const WINDOWS = [
  [1920, 1080, false],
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
    const pose = poseAt(g, SCENES[id].rest, { x: 0, y: 0, unit: 1 });
    const outer = OUTER * pose.unit;
    expect(outer).toBeGreaterThan(24);
    expect(touches(pose, box.text[id])).toBe(false);
    expect(pose.y - outer).toBeGreaterThan(HEADER);
    expect(pose.y + outer).toBeLessThan(height);
    expect(pose.x - outer).toBeGreaterThan(0);
    expect(pose.x + outer).toBeLessThan(width);
  });

  it("ends as the icon in the header", () => {
    const { icon } = box;
    const pose = poseAt(g, FILM_END, { x: 0, y: 0, unit: 1 });
    expect(pose.x).toBeCloseTo(icon.x);
    expect(pose.y).toBeCloseTo(icon.y);
    expect(pose.unit).toBeCloseTo(icon.size / 44);
  });

  it("changes place unseen: only while the ring is a list", () => {
    const a: Pose = { x: 0, y: 0, unit: 1 };
    const b: Pose = { x: 0, y: 0, unit: 1 };
    for (let s = 0; s < FILM_END; s += 0.01) {
      poseAt(g, s, a);
      poseAt(g, s + 0.01, b);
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

  it("cuts the ring into slices without a hole, and the app to blame is the lower half", () => {
    const pose = poseAt(g, SCENES.sentence.rest, { x: 0, y: 0, unit: 1 });
    const slices = Array.from({ length: g.wall.count }, (_, row) => ({ row, ...cut(g, pose, 5.139, row) }));
    const sorted = [...slices].sort((a, b) => a.from - b.from);
    expect(sorted[0]?.from).toBeCloseTo(-OUTER, 4);
    expect(sorted.at(-1)?.to).toBeCloseTo(OUTER, 4);
    sorted.slice(1).forEach((slice, i) => expect(slice.from).toBeCloseTo(sorted[i]?.to ?? NaN, 4));
    for (const { row, from } of slices) expect(from >= -0.001).toBe(isCulprit(row));
  });
});

function cut(g: ReturnType<typeof buildGeometry>, pose: Pose, s: number, row: number): Slice {
  return sliceAt(g, pose, s, row, { open: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 });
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
