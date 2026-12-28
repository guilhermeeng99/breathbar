import { CULPRIT_APP, PROCESSES } from "./processes";
import { type Geometry, INNER, OUTER, type Pose } from "./geometry";
import type { Palette } from "./palette";
import { clamp01, gatheredAt, lerp, litAt, openedAt, ramp } from "./timeline";

/**
 * The ring as the process list and back (SPEC-0037 §3.1). Each row of the list is a slice of
 * the ring: its ink stretches and thins into the line under the row. On the way back the rows of
 * the app to blame sink into the lower half, and they are the water.
 */
export interface Slice {
  /** 0: part of the ring. 1: a row of the list. */
  open: number;
  /** 0: a thin line. 1: the whole row is marked. */
  lit: number;
  /** Its edges on the screen, and those it has inside the ring (units from the centre). */
  top: number;
  bottom: number;
  from: number;
  to: number;
}

/** How far the first and the last row are apart during a change, as a share of it. */
const STAGGER = 0.5;
const LINE = 1;
/** Points along the edge of a slice, so a thick one still follows the curve of the ring. */
const STEPS = 12;

const staggered = (k: number, order: number) => ramp(k * (1 + STAGGER) - order * STAGGER, 0, 1);

export const isCulprit = (row: number) => PROCESSES[row]?.app === CULPRIT_APP;

/** Whether the ring is (partly) a list at `s`. */
export const isList = (s: number) => openedAt(s) > 0 && gatheredAt(s) < 1;

export function sliceAt(g: Geometry, pose: Pose, s: number, row: number, out: Slice): Slice {
  const { wall } = g;
  const gathered = gatheredAt(s);
  const order = row / (wall.count - 1);
  const slices = gathered > 0 ? wall.closing : wall.opening;
  out.open = gathered > 0 ? 1 - staggered(gathered, order) : staggered(openedAt(s), order);
  out.lit = isCulprit(row) ? ramp(litAt(s) * 1.5 - order * 0.5, 0, 0.5) : 0;
  out.from = slices[row * 2] ?? 0;
  out.to = slices[row * 2 + 1] ?? 0;
  const line = wall.top + (row + 1) * wall.pitch;
  const thick = lerp(LINE, wall.pitch, out.lit);
  out.top = lerp(pose.y + out.from * pose.unit, line - thick, out.open);
  out.bottom = lerp(pose.y + out.to * pose.unit, line, out.open);
  return out;
}

/** Half the width of the ring's outer and inner edge at height `y`. */
const outerAt = (y: number) => Math.sqrt(Math.max(0, OUTER ** 2 - y ** 2));
const innerAt = (y: number) => Math.sqrt(Math.max(0, INNER ** 2 - y ** 2));

/**
 * Fills a slice. Below the water it is one piece from side to side; above, it is the two sides of
 * the ring, which stretch until they meet in the middle.
 */
function fillSlice(ctx: CanvasRenderingContext2D, g: Geometry, pose: Pose, slice: Slice): void {
  const { left, right } = g.wall;
  const middle = (left + right) / 2;
  const edge = (sign: -1 | 1, outer: boolean, down: boolean) => {
    for (let i = 0; i <= STEPS; i++) {
      const t = down ? i / STEPS : 1 - i / STEPS;
      const y = lerp(slice.from, slice.to, t);
      const inRing = pose.x + sign * pose.unit * (outer ? outerAt(y) : innerAt(y));
      ctx.lineTo(lerp(inRing, outer ? (sign < 0 ? left : right) : middle, slice.open), lerp(slice.top, slice.bottom, t));
    }
  };
  ctx.beginPath();
  if (slice.from >= -0.001) {
    edge(-1, true, true);
    edge(1, true, false);
  } else {
    for (const sign of [-1, 1] as const) {
      edge(sign, true, true);
      edge(sign, false, false);
      ctx.closePath();
    }
  }
  ctx.fill();
}

const slice: Slice = { open: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 };

export function drawSlices(ctx: CanvasRenderingContext2D, g: Geometry, pose: Pose, s: number, colors: Palette): void {
  for (let row = 0; row < g.wall.count; row++) {
    sliceAt(g, pose, s, row, slice);
    // The colour of the ring gives way to that of a line only while it is thin.
    const faded = clamp01(ramp(slice.open, 0.55, 1) * (1 - slice.lit));
    if (faded < 1) {
      ctx.globalAlpha = 1 - faded;
      ctx.fillStyle = colors.strained;
      fillSlice(ctx, g, pose, slice);
    }
    if (faded > 0) {
      ctx.globalAlpha = faded;
      ctx.fillStyle = colors.line;
      fillSlice(ctx, g, pose, slice);
    }
  }
  ctx.globalAlpha = 1;
}
