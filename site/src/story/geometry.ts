import { CULPRIT_APP, PROCESSES } from "./processes";
import { clamp01, lerp, movedAt, ramp } from "./timeline";

/**
 * Where everything stands in a window of a given size (SPEC-0037 §3.3). Lengths of the ring are in
 * the units of `tray-template.svg`: a box of 44, a ring of radius 15 drawn with a pen of 3.5.
 */
export const RING = 15;
export const PEN = 3.5;
export const OUTER = RING + PEN / 2;
export const INNER = RING - PEN / 2;
const BOX = 44;

/** The ring: its centre, and how many px one unit of the glyph is. */
export interface Pose {
  x: number;
  y: number;
  unit: number;
}

export interface Box {
  width: number;
  height: number;
  /** How far down the drawing is seen: past `height` once a phone has hidden its address bar. */
  reach: number;
  /** Height the fixed header covers. */
  header: number;
  /** Text below or above the drawing, instead of beside it. */
  stacked: boolean;
  /** Size of the page's text: 16, unless the visitor's browser says otherwise. */
  rem: number;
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
  /**
   * The slice of the ring each row comes from, and the one it goes back to, as heights in units.
   * Only the rows of the app to blame go back: they are the lower half, the water.
   */
  opening: Float32Array;
  closing: Float32Array;
}

/** The menu bar of the last scene: a piece of a real one, enlarged until its icon is a drawing. */
export interface Strip {
  bottom: number;
  /** Middle line of what is in it, and the outer radius of the ring: its neighbours are as large. */
  middle: number;
  outer: number;
  wifi: number;
  ring: number;
  battery: number;
  /** The right edge of the clock. */
  clock: number;
}

export interface Geometry {
  width: number;
  height: number;
  /** See `Box`. */
  reach: number;
  /** Height the fixed header covers. */
  header: number;
  stacked: boolean;
  poses: Record<"hero" | "load" | "sentence" | "breathe" | "bar", Pose>;
  /** The ring as the icon in the header. */
  icon: Pose;
  wall: Wall;
  strip: Strip;
}

const MARGIN = 28;
const ROWS_WANTED = 30;
/** In rem, so that large text still has a row of its own. */
const LOWEST_ROW = 1.5625;

/** Up to the first width the ring of `breathe` fills what its text leaves; from the second on it has air. */
const FULL = 1440;
const AIRY = 1512;
/** The least of that air, on both sides of the ring. */
const BREATHE_AIR = 64;

/** The largest ring around (x, y) that keeps its distance from every edge given. */
function poseIn(x: number, y: number, outer: number): Pose {
  return { x, y, unit: Math.max(1, outer) / OUTER };
}

function buildPoses(box: Box): Omit<Geometry["poses"], "bar"> {
  const { width: w, height: h, header, icon, text } = box;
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
    };
  }
  // The ring stands under its own icon, so the way up to the menu bar is straight.
  const axis = icon.x < w * 0.86 ? icon.x : w * 0.74;
  const middle = header + free * 0.5;
  const beside = (captionRight: number, share: number) =>
    poseIn(axis, middle, Math.min(free * share, w - axis - MARGIN, axis - captionRight - MARGIN));
  // The longest line of the story leaves the least room: here the ring takes the middle of it.
  const rest = (w - text.sentence.right) / 2;
  const air = Math.min(96, Math.max(MARGIN, w * 0.055));
  const loadOuter = Math.min(free * 0.36, (text.load.left - MARGIN * 2) / 2.2);
  // A wide window has room to spare on the right: there the ring moves away from its text.
  const wide = clamp01((w - FULL) / (AIRY - FULL));
  const half = (w - text.breathe.right) / 2;
  const breatheOuter = Math.min(beside(text.breathe.right, 0.4).unit * OUTER, half - lerp(MARGIN, BREATHE_AIR, wide));
  const aside = Math.max(axis, text.breathe.right + Math.min(half, air + breatheOuter));
  return {
    hero: beside(text.hero.right, 0.37),
    load: poseIn(Math.max(loadOuter + MARGIN, text.load.left * 0.52), header + free * 0.55, loadOuter),
    sentence: poseIn(text.sentence.right + rest, middle, Math.min(free * 0.32, rest - air)),
    breathe: poseIn(lerp(axis, aside, wide), middle, breatheOuter),
  };
}

/** Widths in outer radii of the ring. The ring stands between two neighbours; the clock ends the row. */
const STRIP = { height: 3.5, gap: 0.62, wifi: 1.3, battery: 1.6, clock: 2.15 } as const;
/** The most the ring may take of the height of the window, and in px. */
const STRIP_SHARE = 0.071;
const STRIP_OUTER = 78;
/** Air between the menu bar and the text below it: more than the header, which must not cover a word. */
const STRIP_AIR = 14;

function buildStrip({ width: w, height: h, header, icon, text }: Box): Strip {
  const { height, gap, wifi, battery, clock } = STRIP;
  const margin = Math.min(MARGIN, w * 0.045);
  const after = 1 + gap + battery + gap + clock;
  const before = 1 + gap + wifi;
  const room = text.bar.top - header * 2 - STRIP_AIR;
  const largest = Math.min(STRIP_OUTER, h * STRIP_SHARE, (w - margin * 2) / (before + after));
  const outer = Math.max(1, Math.min(largest, room / height));
  // Under its own icon if the clock still fits beside it.
  const x = Math.min(icon.x, w - margin - after * outer);
  return {
    bottom: header + height * outer,
    middle: header + (height * outer) / 2,
    outer,
    wifi: x - (1 + gap + wifi / 2) * outer,
    ring: x,
    battery: x + (1 + gap + battery / 2) * outer,
    clock: x + after * outer,
  };
}

/** The slices of the ring, as heights in units from its centre: see `Wall`. */
function slicesOf(count: number): Pick<Wall, "opening" | "closing"> {
  const opening = new Float32Array(count * 2);
  const closing = new Float32Array(count * 2);
  const isCulprit = PROCESSES.slice(0, count).map((p) => p.app === CULPRIT_APP);
  const culprits = isCulprit.filter(Boolean).length;
  let rank = 0;
  for (let i = 0; i < count; i++) {
    // Equal slices of an even number: the edge of the water is then the edge of a slice.
    opening[i * 2] = lerp(-OUTER, OUTER, i / count);
    opening[i * 2 + 1] = lerp(-OUTER, OUTER, (i + 1) / count);
    if (!isCulprit[i]) continue;
    closing[i * 2] = (rank / culprits) * OUTER;
    closing[i * 2 + 1] = (++rank / culprits) * OUTER;
  }
  return { opening, closing };
}

function buildWall(box: Box): Wall {
  const { width: w, height: h, reach, header, text } = box;
  const gutter = box.stacked ? text.noise.left : MARGIN;
  const left = box.stacked ? 0 : text.noise.right + MARGIN * 1.6;
  const top = box.stacked ? text.noise.bottom + 18 : header;
  // Whole pixels, so every line comes out equally thick.
  const pitch = Math.round(Math.max(LOWEST_ROW * box.rem, (h - top) / ROWS_WANTED));
  // Enough rows to pass the bottom of the window, and an even number: see `slicesOf`.
  const fits = Math.min(PROCESSES.length, Math.max(8, Math.ceil((reach - top) / pitch)));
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
  const { width, height, reach, header, stacked, icon } = box;
  const strip = buildStrip(box);
  return {
    width,
    height,
    reach,
    header,
    stacked,
    poses: { ...buildPoses(box), bar: poseIn(strip.ring, strip.middle, strip.outer) },
    icon: { x: icon.x, y: icon.y, unit: icon.size / BOX },
    wall: buildWall(box),
    strip,
  };
}

/**
 * How far the ring is on its last way, from the big menu bar into the header (0 to 1), once the
 * stage has scrolled `away` px. It lands when the lower edge of the one reaches that of the other.
 */
export const risenAt = (g: Geometry, away: number) => clamp01(away / (g.strip.bottom - g.header));

/** The ring at `s`, once the stage has scrolled `away` px. While the list is open it changes place unseen. */
export function poseAt(g: Geometry, s: number, away: number, out: Pose): Pose {
  const { hero, load, sentence, breathe, bar } = g.poses;
  if (s < 3.8) return between(hero, load, movedAt("load", s), out);
  if (s < 7) return between(sentence, breathe, movedAt("breathe", s), out);
  between(breathe, bar, movedAt("bar", s), out);
  return away > 0 ? rise(g, away, out) : out;
}

/**
 * The big menu bar is pushed up behind the header, and the ring keeps to the middle of what is left
 * of it, on its way to the side of the icon. Only then does it go up, so it passes under no link.
 */
function rise(g: Geometry, away: number, out: Pose): Pose {
  const { icon } = g;
  const k = risenAt(g, away);
  out.unit *= (icon.unit / out.unit) ** k;
  out.x = lerp(out.x, icon.x, ramp(k, 0.3, 0.86));
  // The header stays where it is, so on the stage that scrolls away its icon moves down.
  out.y = lerp(out.y + away / 2, icon.y + away, ramp(k, 0.8, 1));
  return out;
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
