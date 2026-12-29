import { describe, expect, it } from "vitest";
import { drawBreath, drawWater } from "./glyph";

/** Writes down where a drawing goes: each stroke starts in one direction and ends in another. */
function record(paint: (ctx: CanvasRenderingContext2D) => void) {
  const bends: number[] = [];
  const points: [number, number][] = [];
  let from: [number, number] | undefined;
  let heading: number | undefined;
  const turn = (to: number) => {
    if (heading !== undefined) bends.push(Math.abs(Math.atan2(Math.sin(to - heading), Math.cos(to - heading))));
  };
  const go = (cx: number, cy: number, x: number, y: number) => {
    const [px, py] = from ?? [cx, cy];
    if (from && Math.hypot(x - px, y - py) > 0.001) {
      // A control point on an end of the curve bends nothing: the curve heads for the other end.
      const [ax, ay] = Math.hypot(cx - px, cy - py) > 0.001 ? [cx, cy] : [x, y];
      const [bx, by] = Math.hypot(x - cx, y - cy) > 0.001 ? [cx, cy] : [px, py];
      turn(Math.atan2(ay - py, ax - px));
      heading = Math.atan2(y - by, x - bx);
    }
    from = [x, y];
    points.push(from);
  };
  const ctx = {
    beginPath: () => (from = heading = undefined),
    moveTo: (x: number, y: number) => go(x, y, x, y),
    lineTo: (x: number, y: number) => (from ? go((from[0] + x) / 2, (from[1] + y) / 2, x, y) : go(x, y, x, y)),
    quadraticCurveTo: go,
    arc: () => {},
    fill: () => {},
    stroke: () => {},
  };
  paint(ctx as unknown as CanvasRenderingContext2D);
  return { bends, points };
}

const moment = (breath: number, life = 1) => ({ time: breath * 0.7, life, breath, intro: 1 });
const BREATHS = Array.from({ length: 24 }, (_, i) => (i / 24) * Math.PI * 2);
/** Px for one unit: the icon in the header, and the ring of the first scene. */
const ICON = 0.62;
const LARGE = 16;

describe("the glyph drawn large (SPEC-0037 §3.2, rule 6)", () => {
  // It was a line of 44 straight pieces, and a Retina screen showed every corner.
  it("draws the breath as one curve, without a corner", () => {
    for (const breath of BREATHS) {
      const { bends } = record((ctx) => drawBreath(ctx, moment(breath), 0.4, LARGE, []));
      expect(bends.length).toBeGreaterThan(20);
      expect(Math.max(...bends), `breath ${breath}`).toBeLessThan(0.05);
    }
  });

  it("draws the surface of the water as one curve, also when an app has just hit it", () => {
    for (const splash of [0, 1]) {
      const { bends } = record((ctx) => drawWater(ctx, moment(2), 0, 1, splash));
      expect(Math.max(...bends)).toBeLessThan(0.05);
    }
  });

  it("runs the ends of the breath into the ring, and leaves the icon as it is", () => {
    const reach = (unit: number) => {
      const { points } = record((ctx) => drawBreath(ctx, moment(0, 0), 1.2, unit, []));
      return points.map(([x, y]) => Math.hypot(x, y)).at(-1) ?? 0;
    };
    expect(reach(ICON)).toBeCloseTo(12);
    expect(reach(LARGE)).toBeGreaterThan(14);
    expect(reach(LARGE)).toBeLessThan(15);
  });
});
