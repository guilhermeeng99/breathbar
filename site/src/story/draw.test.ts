import { describe, expect, it } from "vitest";
import { drawStory, type Moment } from "./draw";
import { type Box, buildGeometry, INNER, OUTER, RING } from "./geometry";
import type { Palette } from "./palette";

type Shape = (x: number, y: number) => boolean;
interface Paint {
  color: string;
  /** Whether a point, in units around the centre of the ring, is inside what may be painted. */
  reaches: Shape;
}

/** Writes down each fill and stroke with its colour and with the clips that hold for it. */
function record(draw: (ctx: CanvasRenderingContext2D) => void): Paint[] {
  const paints: Paint[] = [];
  let path: Shape[] = [];
  let state = { color: "", clips: [] as Shape[] };
  const saved: (typeof state)[] = [];
  const paint = () => {
    const { color, clips } = state;
    paints.push({ color, reaches: (x, y) => clips.every((inside) => inside(x, y)) });
  };
  const known: Record<string, unknown> = {
    save: () => saved.push({ ...state }),
    restore: () => (state = saved.pop() ?? state),
    beginPath: () => (path = []),
    rect: (left: number, top: number, width: number, height: number) =>
      path.push((x, y) => x >= left && x <= left + width && y >= top && y <= top + height),
    arc: (cx: number, cy: number, radius: number) => path.push((x, y) => Math.hypot(x - cx, y - cy) <= radius),
    clip: (rule?: string) => {
      const shapes = path;
      const inside: Shape = (x, y) => {
        const hits = shapes.filter((shape) => shape(x, y)).length;
        return rule === "evenodd" ? hits % 2 === 1 : hits > 0;
      };
      state = { ...state, clips: [...state.clips, inside] };
    },
    fill: paint,
    stroke: paint,
  };
  const ctx = new Proxy({}, {
    get: (_, key) => known[String(key)] ?? (() => {}),
    set: (_, key, value) => {
      if (key === "fillStyle" || key === "strokeStyle") state = { ...state, color: value as string };
      return true;
    },
  });
  draw(ctx as CanvasRenderingContext2D);
  return paints;
}

const COLORS: Palette = {
  ok: "green",
  strained: "amber",
  icon: "icon",
  line: "line",
  bar: "bar",
  neighbour: "neighbour",
  paper: "paper",
  tiles: {},
  letter: "letter",
};

const text = { left: 100, right: 600, top: 300, bottom: 600 };
const box: Box = {
  width: 1440,
  height: 900,
  reach: 900,
  header: 44,
  stacked: false,
  rem: 16,
  icon: { x: 1084, y: 22, size: 27 },
  text: { hero: text, load: { ...text, left: 800, right: 1280 }, noise: text, sentence: text, breathe: text, bar: { ...text, top: 500 } },
};
const geometry = buildGeometry(box);

/** The colours that the ring and the water get at `s`, and where. */
function coloursAt(s: number): Paint[] {
  const moment: Moment = { s, time: 1, life: 1, breath: 1, intro: 1, away: 0 };
  return record((ctx) => drawStory(ctx, geometry, moment, COLORS)).filter(({ color }) => color === "green" || color === "amber");
}

/** Points on both edges and in the middle of the ring, and in the water. */
const POINTS = [INNER, RING, OUTER, 8].flatMap((radius) =>
  Array.from({ length: 72 }, (_, i): [number, number] => {
    const angle = (i / 72) * Math.PI * 2;
    return [Math.cos(angle) * radius, Math.sin(angle) * radius];
  }),
);
const passage = (from: number, to: number) => Array.from({ length: Math.round((to - from) * 200) + 1 }, (_, i) => from + i / 200);

// Green lay under all of the amber, and showed through its soft edges as a thin dark circle.
describe("the change of colour (SPEC-0037 §3.2, rule 6)", () => {
  it.each([["comes", 2.05, 2.4], ["leaves", 6.2, 6.5]])("never paints one colour on the other as Google Chrome %s", (_, from, to) => {
    let shared = 0;
    let both = 0;
    for (const s of passage(from, to)) {
      const paints = coloursAt(s);
      const reached = (color: string, [x, y]: [number, number]) => paints.some((paint) => paint.color === color && paint.reaches(x, y));
      for (const point of POINTS) {
        const [green, amber] = [reached("green", point), reached("amber", point)];
        expect(green || amber, `s = ${s}: nothing at ${point}`).toBe(true);
        if (green && amber) shared++;
      }
      if (new Set(paints.map(({ color }) => color)).size === 2) both++;
    }
    expect(both).toBeGreaterThan(5);
    // Only the one px in which the two meet, which is about one point in 300.
    expect(shared).toBeLessThan(both * POINTS.length * 0.02);
  });

  it("has one colour where a scene rests", () => {
    for (const [s, color] of [[0, "green"], [2.4, "amber"], [5.6, "amber"], [7.1, "green"]] as const) {
      expect([...new Set(coloursAt(s).map((paint) => paint.color))], `s = ${s}`).toEqual([color]);
    }
  });
});
