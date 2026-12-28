import { CULPRIT_APP, PROCESSES } from "./processes";
import { lerp, movedAt } from "./timeline";

/**
 * Where everything stands in a window of a given size (SPEC-0037 §3.3). Lengths of the ring are in
 * the units of `tray-template.svg`: a box of 44, a ring of radius 15 drawn with a pen of 3.5.
 */
export const RING = 15;
export const PEN = 3.5;
export const OUTER = RING + PEN / 2;
export const INNER = RING - PEN / 2;

/** The ring: its centre, and how many px one unit of the glyph is. */
export interface Pose {
  x: number;
  y: number;
  unit: number;
}

export interface Box {
  width: number;
  height: number;
  /** Height the fixed header covers. */
  header: number;
  /** Text below or above the drawing, instead of beside it. */
  stacked: boolean;
  /** The icon in the header: its centre and the width of its box. */
  icon: { x: number; y: number; size: number };
  /** The texts, in px from the top left of the stage: what the drawing must stay clear of. */
  text: Record<"hero" | "load" | "noise" | "sentence" | "breathe" | "bar", Rect>;
}

export interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** The process list. Its lines run off the window; its columns do not. */
export interface Wall {
  left: number;
  right: number;
  /** The columns of text. */
  textLeft: number;
  textRight: number;
  top: number;
  pitch: number;
  count: number;
  /** Slices of the ring each row comes from and goes to, as heights in units: see `slicesOf`. */
  opening: Float32Array;
  closing: Float32Array;
}

export interface Geometry {
  width: number;
  height: number;
  /** Height the fixed header covers. */
  header: number;
  stacked: boolean;
  poses: Record<"hero" | "load" | "sentence" | "breathe" | "bar", Pose>;
  wall: Wall;
}

const MARGIN = 28;
const ROWS_WANTED = 30;
const LOWEST_ROW = 25;

/** The largest ring around (x, y) that keeps its distance from every edge given. */
function poseIn(x: number, y: number, outer: number): Pose {
  return { x, y, unit: Math.max(1, outer) / OUTER };
}

function buildPoses(box: Box): Geometry["poses"] {
  const { width: w, height: h, header, icon, text } = box;
  const bar = { x: icon.x, y: icon.y, unit: icon.size / 44 };
  const free = h - header;
  if (box.stacked) {
    const over = (captionTop: number, share: number) => {
      const room = captionTop - header;
      const outer = Math.min(room / 2 - MARGIN * 0.8, w * share);
      return poseIn(w / 2, header + room / 2 + 4, outer);
    };
    return {
      hero: over(text.hero.top, 0.38),
      load: over(text.load.top, 0.4),
      sentence: over(text.sentence.top, 0.32),
      breathe: over(text.breathe.top, 0.4),
      bar,
    };
  }
  // The ring stands under its own icon, so the way up to the menu bar is straight.
  const axis = icon.x < w * 0.86 ? icon.x : w * 0.74;
  const middle = header + free * 0.5;
  const beside = (captionRight: number, share: number) =>
    poseIn(axis, middle, Math.min(free * share, w - axis - MARGIN, axis - captionRight - MARGIN));
  const loadOuter = Math.min(free * 0.36, (text.load.left - MARGIN * 2) / 2.2);
  return {
    hero: beside(text.hero.right, 0.37),
    load: poseIn(Math.max(loadOuter + MARGIN, text.load.left * 0.52), header + free * 0.55, loadOuter),
    sentence: beside(text.sentence.right, 0.27),
    breathe: beside(text.breathe.right, 0.4),
    bar,
  };
}

/** Row `i` of the list as a slice of the ring: from which height to which, in units from the centre. */
function slicesOf(count: number): Pick<Wall, "opening" | "closing"> {
  const opening = new Float32Array(count * 2);
  const closing = new Float32Array(count * 2);
  const isCulprit = PROCESSES.slice(0, count).map((p) => p.app === CULPRIT_APP);
  const culprits = isCulprit.filter(Boolean).length;
  let up = 0;
  let down = 0;
  for (let i = 0; i < count; i++) {
    // Equal slices of an even number: the edge of the water is then the edge of a slice.
    opening[i * 2] = lerp(-OUTER, OUTER, i / count);
    opening[i * 2 + 1] = lerp(-OUTER, OUTER, (i + 1) / count);
    // The app to blame sinks: its rows are the lower half, the water. The others are the empty half.
    const [rank, of, from] = isCulprit[i] ? [down++, culprits, 0] : [up++, count - culprits, -OUTER];
    closing[i * 2] = from + (rank / of) * OUTER;
    closing[i * 2 + 1] = from + ((rank + 1) / of) * OUTER;
  }
  return { opening, closing };
}

function buildWall(box: Box): Wall {
  const { width: w, height: h, header, text } = box;
  const gutter = box.stacked ? text.noise.left : MARGIN;
  const left = box.stacked ? 0 : text.noise.right + MARGIN * 1.6;
  const top = box.stacked ? text.noise.bottom + 18 : header;
  const free = h - top;
  // Whole pixels, so every line comes out equally thick.
  const pitch = Math.max(LOWEST_ROW, Math.round(free / ROWS_WANTED));
  // Enough rows to pass the bottom of the window, and an even number: see `slicesOf`.
  const fits = Math.min(PROCESSES.length, Math.max(8, Math.ceil(free / pitch)));
  const count = fits - (fits % 2);
  return {
    left,
    right: w + 2,
    textLeft: left + gutter,
    textRight: w - gutter,
    top: Math.round(top) + pitch,
    pitch,
    count,
    ...slicesOf(count),
  };
}

export function buildGeometry(box: Box): Geometry {
  const { width, height, header, stacked } = box;
  return { width, height, header, stacked, poses: buildPoses(box), wall: buildWall(box) };
}

/** The ring at `s`. While the list is open there is none, and it changes place unseen. */
export function poseAt(g: Geometry, s: number, out: Pose): Pose {
  const { hero, load, sentence, breathe, bar } = g.poses;
  if (s < 3.8) return between(hero, load, movedAt("load", s), out);
  if (s < 7) return between(sentence, breathe, movedAt("breathe", s), out);
  return between(breathe, bar, movedAt("bar", s), out);
}

function between(a: Pose, b: Pose, k: number, out: Pose): Pose {
  // A ring that shrinks 20 times must do so by the same share all the way, or it ends in a jump.
  out.unit = a.unit * (b.unit / a.unit) ** k;
  // Tied to the size, the centre keeps heading for its goal on a straight line.
  const along = Math.abs(a.unit - b.unit) < a.unit * 0.6 ? k : (a.unit - out.unit) / (a.unit - b.unit);
  out.x = lerp(a.x, b.x, along);
  out.y = lerp(a.y, b.y, along);
  return out;
}
