import { INNER, OUTER, PEN, RING } from "./geometry";
import { bump, clamp01, lerp, ramp } from "./timeline";
import type { Tile } from "./tiles";

/**
 * The icon itself, in the units of `tray-template.svg` around its centre: the ring, the breath
 * line and the water. All edges are curves, so they stay smooth however large they are drawn.
 */

const TAU = Math.PI * 2;
/** The breath line of the glyph: from -12 to 12, 6 up and 6 down, each half one arc of a parabola. */
const LINE_END = 12;
const LINE_HEIGHT = 6;
const LINE_POINTS = 36;
const SINE = 0.6;
const WATER_POINTS = 28;
/** Drawn large, the ends of the line run on into the ring, up to this far from the centre. */
const JOINED = RING - 0.3;

/** What the glyph needs to know of the moment: see `Moment` in draw.ts. */
export interface Breath {
  time: number;
  life: number;
  breath: number;
  intro: number;
}

/** A line through many points, as one curve. */
function curveThrough(ctx: CanvasRenderingContext2D, count: number, x: (i: number) => number, y: (i: number) => number): void {
  let px = x(0);
  let py = y(0);
  ctx.lineTo(px, py);
  for (let i = 1; i < count; i++) {
    const nx = x(i);
    const ny = y(i);
    // Each point bends the line; the middle between two is where one bend ends and the next begins.
    ctx.quadraticCurveTo(px, py, (px + nx) / 2, (py + ny) / 2);
    px = nx;
    py = ny;
  }
  ctx.quadraticCurveTo(px, py, x(count), y(count));
}

/** `ripple` (0 to 1): how much the surface moves by itself; `splash`: how hard something just hit it. */
export function drawWater(ctx: CanvasRenderingContext2D, m: Breath, water: number, ripple: number, splash: number): void {
  const level = water * INNER;
  if (level >= RING) return;
  const half = Math.sqrt(RING ** 2 - level ** 2);
  const angle = Math.asin(level / RING);
  const swing = m.life * ripple * 0.22 + splash * 0.5;
  const at = (i: number) => lerp(-half, half, i / WATER_POINTS);
  ctx.beginPath();
  curveThrough(ctx, WATER_POINTS, at, (i) => {
    const x = at(i);
    return level + Math.sin(x * 0.62 + m.time * 5.2) * swing - Math.cos(x * 0.3) * splash * 1.1;
  });
  ctx.arc(0, 0, RING, angle, Math.PI - angle);
  ctx.fill();
}

/** How hard the breath line is pushed down by an app that falls through it. */
const pushOf = (tiles: readonly Tile[]) =>
  tiles.reduce((most, tile) => Math.max(most, bump(tile.y, -0.35, 0, 0.45) * tile.size), 0);

/** The breath line. It never touches the water, so the higher the water, the less it can move. */
export function drawBreath(ctx: CanvasRenderingContext2D, m: Breath, water: number, unit: number, tiles: readonly Tile[]): void {
  const room = water * INNER - PEN / 2 - 1;
  // More out than in: any higher, and the inside of a bend this thick comes to a point.
  const deep = LINE_HEIGHT * (1 + (Math.sin(m.breath) * 0.17 - 0.09) * m.life) * m.intro;
  const height = Math.max(0, Math.min(deep, room));
  // With no room left the line thins into the edge of the water: "Under strain" has none.
  const thick = PEN * clamp01((room + 1) / 2.5);
  if (thick <= 0) return;
  const push = pushOf(tiles) * Math.min(5, Math.max(0, room)) * 0.9;
  const lift = (PEN - thick) / 2;
  const x = (i: number) => lerp(-LINE_END, LINE_END, i / LINE_POINTS);
  const y = (i: number) => {
    const t = i / LINE_POINTS;
    const half = (t * 2) % 1;
    // The arcs of the glyph, with some of a sine: arcs alone bend the other way at once in the middle.
    const own = (t < 0.5 ? -1 : 1) * lerp(4 * half * (1 - half), Math.sin(half * Math.PI), SINE) * height;
    const drift = Math.sin(t * TAU - m.breath * 2) * Math.sin(t * Math.PI) ** 2 * height * 0.18 * m.life;
    return own + drift + Math.exp(-(((t - 0.5) / 0.16) ** 2)) * push + lift;
  };
  // The icon's line ends just inside the ring, on round ends nobody can see at 27 px. Large, they
  // would stick out of it as two knobs: there the line runs on, straight, into the ring.
  const slope = (lerp(4, Math.PI, SINE) * height) / LINE_END;
  const along = 1 / Math.sqrt(1 + slope ** 2);
  const inward = LINE_END * along;
  const reach = (Math.sqrt(inward ** 2 + JOINED ** 2 - LINE_END ** 2) - inward) * along * ramp(unit, 0.8, 2.4);
  ctx.beginPath();
  ctx.moveTo(-LINE_END - reach, slope * reach + lift);
  curveThrough(ctx, LINE_POINTS, x, y);
  ctx.lineTo(LINE_END + reach, -slope * reach + lift);
  ctx.lineWidth = thick;
  ctx.lineCap = ctx.lineJoin = "round";
  ctx.stroke();
}

/** The ring, open at the top by `gap` to each side (radians), with round ends or `cut` ones. */
export function drawRing(ctx: CanvasRenderingContext2D, gap: number, cut: boolean): void {
  ctx.lineWidth = PEN;
  ctx.lineCap = cut ? "butt" : "round";
  ctx.beginPath();
  ctx.arc(0, 0, RING, -Math.PI / 2 + gap, -Math.PI / 2 - gap + TAU);
  ctx.stroke();
}

/** How far the ring reaches, with its swelling: enough for a circle that hides all of it. */
export const SPREAD = OUTER * 2.2;
