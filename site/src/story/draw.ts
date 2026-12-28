import { type Geometry, INNER, OUTER, PEN, type Pose, poseAt, RING } from "./geometry";
import type { Palette } from "./palette";
import { PROCESSES } from "./processes";
import { drawSlices, isList, type Slice, sliceAt } from "./slices";
import { gapAt, placeTiles, splashAt, type Tile, waterAt } from "./tiles";
import { bump, clamp01, fallenAt, gatheredAt, lerp, movedAt, ramp, STRAINS_AT } from "./timeline";

/** Draws the story for one moment (SPEC-0037). Flat shapes only: no glow, no blur, no gradient. */
export interface Moment {
  s: number;
  /** Seconds, for what moves by itself; `life` (0 to 1) is how much of it is left. */
  time: number;
  life: number;
  /** Where the breath is, in radians: it runs faster when the ring is full. */
  breath: number;
  /** 0 to 1: the first breath, when the page opens. */
  intro: number;
  /** Part of the still version, where the icon in the header cannot stand in for the ring. */
  still?: boolean;
}

const TAU = Math.PI * 2;
/** The breath line of the glyph: from -12 to 12, 6 up and 6 down. */
const LINE_END = 12;
const LINE_HEIGHT = 6;
const LINE_POINTS = 44;
const WATER_POINTS = 28;
const CHROME = 4;
/** How many outlines the ring leaves on its way to the menu bar. */
const TRAIL = 14;
const TRAIL_PEN = 1.5;

// Scratch space, reused for every frame.
const tiles: Tile[] = [];
const pose: Pose = { x: 0, y: 0, unit: 1 };
const slice: Slice = { open: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 };

/** The ring breathes in and out by a little; a full one only pants. */
function swell(m: Moment, full: number): number {
  return (1 + Math.sin(m.breath) * m.life * lerp(0.022, 0.009, full)) * lerp(0.94, 1, m.intro);
}

function drawWater(ctx: CanvasRenderingContext2D, m: Moment, water: number, splash: number): void {
  const level = water * INNER;
  if (level >= RING) return;
  const half = Math.sqrt(RING ** 2 - level ** 2);
  const angle = Math.asin(level / RING);
  const ripple = m.life * 0.22 + splash * 0.5;
  ctx.beginPath();
  for (let i = 0; i <= WATER_POINTS; i++) {
    const x = lerp(-half, half, i / WATER_POINTS);
    const wave = Math.sin(x * 0.62 + m.time * 5.2) * ripple - Math.cos(x * 0.3) * splash * 1.1;
    ctx.lineTo(x, level + wave);
  }
  ctx.arc(0, 0, RING, angle, Math.PI - angle);
  ctx.fill();
}

/** The breath line. It never touches the water, so the higher the water, the less it can move. */
function drawBreath(ctx: CanvasRenderingContext2D, m: Moment, water: number): void {
  const room = water * INNER - PEN / 2 - 1;
  const deep = LINE_HEIGHT * (1 + Math.sin(m.breath) * m.life * 0.3) * m.intro;
  const height = Math.max(0, Math.min(deep, room));
  // With no room left the line thins into the edge of the water: "Under strain" has none.
  const thick = PEN * clamp01((room + 1) / 2.5);
  if (thick <= 0) return;
  const falling = tiles.reduce((most, tile) => Math.max(most, bump(tile.y, -0.35, 0, 0.45) * tile.size), 0);
  ctx.beginPath();
  for (let i = 0; i <= LINE_POINTS; i++) {
    const t = i / LINE_POINTS;
    const own = -Math.sin(t * TAU) * height;
    const drift = Math.sin(t * TAU * 2 - m.breath * 2) * Math.sin(t * Math.PI) * height * 0.16 * m.life;
    const dent = Math.exp(-(((t - 0.5) / 0.16) ** 2)) * falling * Math.min(5, Math.max(0, room)) * 0.9;
    ctx.lineTo(lerp(-LINE_END, LINE_END, t), own + drift + dent + (PEN - thick) / 2);
  }
  ctx.lineWidth = thick;
  ctx.stroke();
}

function drawRing(ctx: CanvasRenderingContext2D, gap: number): void {
  ctx.lineWidth = PEN;
  ctx.beginPath();
  ctx.arc(0, 0, RING, -Math.PI / 2 + gap, -Math.PI / 2 - gap + TAU);
  ctx.stroke();
}

/** An app: a tile and its initial, `size` px wide, as in the demo's panel. */
function drawTile(ctx: CanvasRenderingContext2D, colors: Palette, key: string, x: number, y: number, size: number, turn: number, edge = 0): void {
  const look = colors.tiles[key];
  if (!look || size < 1) return;
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(turn);
  ctx.scale(size / 40, size / 40);
  ctx.fillStyle = look[0];
  ctx.beginPath();
  ctx.roundRect(-20, -20, 40, 40, 9);
  if (edge > 0) {
    // In px, whatever the size of the tile: a deck of cards, not a smear.
    ctx.lineWidth = (edge * 80) / size;
    ctx.strokeStyle = colors.paper;
    ctx.stroke();
  }
  ctx.fill();
  ctx.fillStyle = colors.letter;
  ctx.fillText(look[1], 0, 8);
  ctx.restore();
}

/** The header has no background of its own here: what crosses it must not run through its links. */
function passBehindHeader(ctx: CanvasRenderingContext2D, g: Geometry): void {
  ctx.beginPath();
  ctx.rect(0, g.header, g.width, g.height);
  ctx.clip();
}

function drawTiles(ctx: CanvasRenderingContext2D, g: Geometry, m: Moment, scale: number, colors: Palette): void {
  const leaving = 1 - ramp(movedAt("bar", m.s), 0, 0.4);
  // The sentence names one app: the others step back.
  const aside = ramp(gatheredAt(m.s), 0.7, 1) * (1 - movedAt("breathe", m.s));
  ctx.save();
  passBehindHeader(ctx, g);
  for (const [i, tile] of tiles.entries()) {
    if (fallenAt(i, m.s) <= 0) continue;
    ctx.globalAlpha = tile.key === "chrome" ? 1 : 1 - aside * 0.72;
    const px = INNER * scale;
    drawTile(ctx, colors, tile.key, pose.x + tile.x * px, pose.y + tile.y * px, tile.size * px * leaving, tile.turn);
  }
  ctx.restore();
}

/** Every process of an app comes out of its tile and goes back into it. */
function dealTiles(ctx: CanvasRenderingContext2D, g: Geometry, s: number, colors: Palette): void {
  const { wall } = g;
  const small = Math.min(16, wall.pitch * 0.62);
  const px = INNER * pose.unit;
  const aside = ramp(gatheredAt(s), 0.7, 1);
  for (let row = wall.count - 1; row >= 0; row--) {
    const tile = tiles.find((t) => t.key === PROCESSES[row]?.app);
    if (!tile) continue;
    const { open } = sliceAt(g, pose, s, row, slice);
    const y = wall.top + (row + 0.5) * wall.pitch;
    ctx.globalAlpha = tile.key === "chrome" ? 1 : 1 - aside * 0.72;
    drawTile(
      ctx,
      colors,
      tile.key,
      lerp(pose.x + tile.x * px, wall.textLeft + small / 2, open),
      lerp(pose.y + tile.y * px, y, open),
      lerp(tile.size * px, small, ramp(open, 0, 0.8)),
      0,
      bump(open, 0, 0.12, 1) * 2,
    );
  }
  ctx.globalAlpha = 1;
}

/** Paints in the colour of "All good", then again inside the circle the other colour has reached. */
function inBoth(ctx: CanvasRenderingContext2D, s: number, colors: Palette, paint: () => void): void {
  const spread = ramp(fallenAt(CHROME, s), STRAINS_AT - 0.12, 0.98);
  if (spread < 1) {
    ctx.fillStyle = ctx.strokeStyle = colors.ok;
    paint();
  }
  if (spread <= 0) return;
  ctx.save();
  if (spread < 1) {
    ctx.beginPath();
    ctx.arc(0, (tiles[CHROME]?.y ?? 0) * INNER, spread * OUTER * 2.2, 0, TAU);
    ctx.clip();
  }
  ctx.fillStyle = ctx.strokeStyle = colors.strained;
  paint();
  ctx.restore();
}

/** The outlines the ring leaves behind on its way up: they lead to the icon it became. */
function drawTrail(ctx: CanvasRenderingContext2D, g: Geometry, m: Moment, colors: Palette): void {
  const { breathe, bar } = g.poses;
  ctx.save();
  if (!m.still) passBehindHeader(ctx, g);
  ctx.strokeStyle = colors.trail;
  ctx.lineWidth = TRAIL_PEN;
  for (let i = 0; i < TRAIL; i++) {
    const k = i / TRAIL;
    const unit = breathe.unit * (bar.unit / breathe.unit) ** k;
    if (unit < pose.unit * 1.02) break;
    const along = (breathe.unit - unit) / (breathe.unit - bar.unit);
    const y = lerp(breathe.y, bar.y, along);
    // A breath goes up through them while somebody is there.
    const pulse = 0.5 + 0.5 * Math.sin(m.breath + k * TAU);
    ctx.globalAlpha = lerp(1, 0.45 + 0.55 * pulse, m.life);
    ctx.beginPath();
    ctx.arc(lerp(breathe.x, bar.x, along), y, OUTER * unit, 0, TAU);
    ctx.stroke();
  }
  ctx.restore();
}

export function drawStory(ctx: CanvasRenderingContext2D, g: Geometry, m: Moment, colors: Palette): void {
  const { s } = m;
  ctx.clearRect(0, 0, g.width, g.height);
  poseAt(g, s, pose);
  placeTiles(s, pose.y / (pose.unit * INNER), tiles);
  if (isList(s)) {
    drawSlices(ctx, g, pose, s, colors);
    dealTiles(ctx, g, s, colors);
    return;
  }
  const home = movedAt("bar", s);
  if (home > 0) drawTrail(ctx, g, m, colors);
  // Now the icon in the header itself takes over.
  if (home >= 1 && !m.still) return;
  const water = lerp(waterAt(s), 1.2, ramp(home, 0, 0.35));
  const still = { ...m, life: m.life * (1 - home) };
  const scale = pose.unit * swell(still, 1 - clamp01(water / 0.4));
  const inUnits = (paint: () => void) => {
    ctx.save();
    ctx.translate(pose.x, pose.y);
    ctx.scale(scale, scale);
    paint();
    ctx.restore();
  };
  inUnits(() => inBoth(ctx, s, colors, () => drawWater(ctx, still, water, splashAt(s))));
  drawTiles(ctx, g, m, scale, colors);
  const glyph = () => {
    drawBreath(ctx, still, water);
    drawRing(ctx, gapAt(s, tiles));
  };
  inUnits(() => {
    ctx.lineCap = "round";
    inBoth(ctx, s, colors, glyph);
    // In the menu bar the icon is black or white like its neighbours.
    ctx.globalAlpha = ramp(home, 0.75, 1);
    ctx.strokeStyle = colors.icon;
    if (home > 0.75) glyph();
    ctx.globalAlpha = 1;
  });
}
