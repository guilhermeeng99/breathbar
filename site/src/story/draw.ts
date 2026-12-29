import { dealTiles, drawTiles } from "./apps";
import { type Geometry, INNER, OUTER, type Pose, poseAt, risenAt } from "./geometry";
import { type Breath, drawBreath, drawRing, drawWater, SPREAD } from "./glyph";
import { drawMenuBar } from "./menubar";
import type { Palette } from "./palette";
import { drawSlices, isClosing, isList } from "./slices";
import { clamp01, closedAt, fallenAt, lerp, movedAt, ramp, STRAINS_AT } from "./timeline";
import { gapAt, placeTiles, splashAt, type Tile, waterAt } from "./tiles";

/** Draws the story for one moment (SPEC-0037). Flat shapes only: no glow, no blur, no gradient. */
export interface Moment extends Breath {
  s: number;
  /** Seconds, for what moves by itself; `life` (0 to 1) is how much of it is left. */
  time: number;
  life: number;
  /** Where the breath is, in radians: it runs faster when the ring is full. */
  breath: number;
  /** 0 to 1: the first breath, when the page opens. */
  intro: number;
  /** Px the stage has scrolled away, once the story is over. */
  away: number;
}

const TAU = Math.PI * 2;
const CHROME = 4;
/** Smaller than this it is a dot, not a drawing. Only a still screen can leave so little room. */
const SMALLEST = 24;

// Scratch space, reused for every frame.
const tiles: Tile[] = [];
const pose: Pose = { x: 0, y: 0, unit: 1 };

/** The ring breathes in and out by a little; a full one only pants. */
function swell(m: Breath, full: number): number {
  return (1 + Math.sin(m.breath) * m.life * lerp(0.022, 0.009, full)) * lerp(0.94, 1, m.intro);
}

/** The header has no background of its own here: what crosses it must not run through its links. */
function behindHeader(ctx: CanvasRenderingContext2D, g: Geometry, paint: () => void): void {
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, g.header, g.width, g.reach - g.header);
  ctx.clip();
  paint();
  ctx.restore();
}

/**
 * Paints in the colour of "All good", and in the other one inside the circle that it has reached. Never
 * one on top of the other: the first would show as a thin line along every soft edge of the second.
 */
function inBoth(ctx: CanvasRenderingContext2D, s: number, unit: number, colors: Palette, paint: () => void): void {
  const spread = ramp(fallenAt(CHROME, s), STRAINS_AT - 0.12, 0.98);
  const radius = spread * SPREAD;
  const middle = (tiles[CHROME]?.y ?? 0) * INNER;
  const within = (color: string, clip?: () => void) => {
    ctx.save();
    if (clip) {
      ctx.beginPath();
      clip();
      ctx.clip("evenodd");
    }
    ctx.fillStyle = ctx.strokeStyle = color;
    paint();
    ctx.restore();
  };
  if (spread <= 0) return within(colors.ok);
  // They share one px where they meet, or the page would show between their soft edges.
  const hole = Math.max(0, radius - 1 / unit);
  if (hole >= Math.abs(middle) + OUTER) return within(colors.strained);
  within(colors.ok, () => {
    ctx.rect(-SPREAD, -SPREAD, SPREAD * 2, SPREAD * 2);
    ctx.moveTo(hole, middle);
    ctx.arc(0, middle, hole, 0, TAU);
  });
  within(colors.strained, () => ctx.arc(0, middle, radius, 0, TAU));
}

/** The surface lies flat where it becomes the edge of a slice, and where slices become the water. */
const rippleAt = (s: number) => (s < 3.8 ? 1 - ramp(s, 2.45, 2.6) : closedAt(s));

/** The ring with all that is in it, in one piece. */
function drawWhole(ctx: CanvasRenderingContext2D, g: Geometry, m: Moment, colors: Palette): void {
  const { s } = m;
  const home = movedAt("bar", s);
  const risen = risenAt(g, m.away);
  const water = lerp(waterAt(s), 1.2, ramp(home, 0, 0.4));
  const calm = { ...m, life: m.life * (1 - risen) };
  const scale = pose.unit * swell(calm, 1 - clamp01(water / 0.4));
  const inUnits = (paint: () => void) => {
    ctx.save();
    ctx.translate(pose.x, pose.y);
    ctx.scale(scale, scale);
    paint();
    ctx.restore();
  };
  inUnits(() => inBoth(ctx, s, scale, colors, () => drawWater(ctx, calm, water, rippleAt(s), splashAt(s))));
  behindHeader(ctx, g, () => drawTiles(ctx, g, pose, tiles, s, scale, 1 - ramp(home, 0, 0.4), colors));
  // After the list the ring closes over the water, from both sides to the top.
  const open = s < 3.8 ? 0 : (1 - closedAt(s)) * (Math.PI / 2);
  const glyph = () => {
    drawBreath(ctx, calm, water, pose.unit, tiles);
    drawRing(ctx, Math.max(open, gapAt(s, tiles)), open > 0);
  };
  inUnits(() => {
    inBoth(ctx, s, scale, colors, glyph);
    // In the header the icon is black or white, as in a real menu bar.
    if (risen <= 0) return;
    ctx.globalAlpha = ramp(risen, 0.3, 1);
    ctx.strokeStyle = colors.icon;
    glyph();
  });
}

export function drawStory(ctx: CanvasRenderingContext2D, g: Geometry, m: Moment, colors: Palette): void {
  const { s, away } = m;
  ctx.clearRect(0, 0, g.width, g.reach);
  poseAt(g, s, away, pose);
  placeTiles(s, pose.y / (pose.unit * INNER), tiles);
  if (isList(s)) {
    drawSlices(ctx, g, pose, s, colors);
    dealTiles(ctx, g, pose, tiles, s, colors);
    if (isClosing(s)) drawTiles(ctx, g, pose, tiles, s, pose.unit, 1, colors);
    return;
  }
  if (g.poses.bar.unit * OUTER >= SMALLEST) drawMenuBar(ctx, g, away > 0 ? g.poses.bar : pose, s, away, colors);
  // At last the icon in the header takes over.
  const fits = away > 0 || pose.unit * OUTER >= SMALLEST;
  if (fits && risenAt(g, away) < 1) drawWhole(ctx, g, m, colors);
}
