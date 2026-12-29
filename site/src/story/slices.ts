import { type Geometry, INNER, OUTER, type Pose } from "./geometry";
import type { Palette } from "./palette";
import { CULPRIT_APP, PROCESSES } from "./processes";
import { clamp01, gatheredAt, hushedAt, lerp, litAt, openedAt, ramp } from "./timeline";

/**
 * The ring as the process list and back (SPEC-0037 §3.1). On the way out each row is a slice of
 * the ring: its ink stretches and thins into the line under the row. On the way back the lit rows
 * of the app to blame, and only they, sink into the lower half of the ring, and they are the water.
 */
export interface Slice {
  /** 0: part of the ring. 1: a row of the list. */
  open: number;
  /** The same for its width: a row on its way back is narrow before it is there, clear of the text. */
  wide: number;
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
const STEPS = 10;
/** Slices that meet in the ring overlap by this much, or a hairline shows between them. */
const OVERLAP = 0.8;

const staggered = (k: number, order: number) => ramp(k * (1 + STAGGER) - order * STAGGER, 0, 1);

export const isCulprit = (row: number) => PROCESSES[row]?.app === CULPRIT_APP;

/** Whether the ring is (partly) a list at `s`. */
export const isList = (s: number) => openedAt(s) > 0 && gatheredAt(s) < 1;
/** From here on the list is on its way back into the ring. */
export const isClosing = (s: number) => hushedAt(s) > 0;

export function sliceAt(g: Geometry, pose: Pose, s: number, row: number, out: Slice): Slice {
  const { wall } = g;
  const closing = isClosing(s);
  const order = row / (wall.count - 1);
  const slices = closing && isCulprit(row) ? wall.closing : wall.opening;
  // Out from the top; back from the bottom, so the ring fills up and the first row leaves last.
  if (closing) out.open = isCulprit(row) ? 1 - staggered(gatheredAt(s), 1 - order) : 1;
  else out.open = staggered(openedAt(s), order);
  out.wide = closing ? out.open ** 2.4 : out.open;
  out.lit = isCulprit(row) ? ramp(litAt(s) * 1.5 - order * 0.5, 0, 0.5) : 0;
  out.from = slices[row * 2] ?? 0;
  out.to = slices[row * 2 + 1] ?? 0;
  const line = wall.top + (row + 1) * wall.pitch;
  const thick = lerp(LINE, wall.pitch, out.lit);
  const seam = closing ? OVERLAP : 0;
  out.top = lerp(pose.y + out.from * pose.unit, line - thick, out.open);
  out.bottom = lerp(pose.y + Math.min(OUTER * pose.unit, out.to * pose.unit + seam), line, out.open);
  return out;
}

/** Where the text of a row stands now: in the middle of its slice, at last just above its line. */
export function rowMiddle({ wall }: Geometry, pose: Pose, row: number, { from, to, open }: Slice): number {
  return lerp(pose.y + ((from + to) / 2) * pose.unit, wall.top + (row + 0.5) * wall.pitch, open);
}

/** Half the width of a circle at height `y`. */
const widthAt = (radius: number, y: number) => Math.sqrt(Math.max(0, radius ** 2 - y ** 2));
const angleAt = (radius: number, y: number) => Math.asin(Math.max(-1, Math.min(1, y / radius)));

/** One side of a slice: along the ring's outer or inner edge at first, straight at last. */
function traceEdge(ctx: CanvasRenderingContext2D, pose: Pose, slice: Slice, sign: -1 | 1, radius: number, goal: number, down: boolean): void {
  const { from, to, top, bottom, wide } = slice;
  const first = angleAt(radius, from);
  const last = angleAt(radius, to);
  for (let i = -1; i <= STEPS + 1; i++) {
    const step = down ? i : STEPS - i;
    // Even steps along the circle; the two extra points are the ends of the slice itself.
    const y = step < 0 ? from : step > STEPS ? to : radius * Math.sin(lerp(first, last, step / STEPS));
    const inRing = pose.x + sign * pose.unit * widthAt(radius, y);
    ctx.lineTo(lerp(inRing, goal, wide), lerp(top, bottom, clamp01((y - from) / (to - from))));
  }
}

/**
 * Fills a slice. Below the water it is one piece from side to side; above, it is the two sides of
 * the ring, which stretch until they meet in the middle.
 */
function fillSlice(ctx: CanvasRenderingContext2D, g: Geometry, pose: Pose, slice: Slice): void {
  const { left, right } = g.wall;
  const middle = (left + right) / 2;
  ctx.beginPath();
  if (slice.from >= -0.001) {
    traceEdge(ctx, pose, slice, -1, OUTER, left, true);
    traceEdge(ctx, pose, slice, 1, OUTER, right, false);
  } else {
    for (const sign of [-1, 1] as const) {
      traceEdge(ctx, pose, slice, sign, OUTER, sign < 0 ? left : right, true);
      traceEdge(ctx, pose, slice, sign, INNER, middle, false);
      ctx.closePath();
    }
  }
  ctx.fill();
}

const slice: Slice = { open: 0, wide: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 };

/** The lines of the list, and the lit rows. */
export function drawSlices(ctx: CanvasRenderingContext2D, g: Geometry, pose: Pose, s: number, colors: Palette): void {
  const others = 1 - hushedAt(s);
  for (let row = 0; row < g.wall.count; row++) {
    sliceAt(g, pose, s, row, slice);
    const there = isCulprit(row) ? 1 : others;
    if (there <= 0) continue;
    // The colour of the ring gives way to that of a line only while it is thin.
    const faded = clamp01(ramp(slice.open, 0.55, 1) * (1 - slice.lit));
    if (faded < 1) {
      ctx.globalAlpha = (1 - faded) * there;
      ctx.fillStyle = colors.strained;
      fillSlice(ctx, g, pose, slice);
    }
    if (faded > 0) {
      ctx.globalAlpha = faded * there;
      ctx.fillStyle = colors.line;
      fillSlice(ctx, g, pose, slice);
    }
  }
  ctx.globalAlpha = 1;
}
