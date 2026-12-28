import { sceneSnapshot } from "../demo/scenes";
import { bump, clamp01, fallenAt, lerp, ramp } from "./timeline";

/**
 * The five open apps in the ring. Lengths are in inner radii of the ring, from its centre,
 * y down. The area of an app is its memory in the demo's scene "Under strain".
 */

/** In the order they fall. Google Chrome is last, and by far the largest. */
export const FALLING = ["mail", "spotify", "figma", "slack", "chrome"] as const;
/** From left to right once all lie in the ring: this order puts the weight in the middle. */
const SIDE_BY_SIDE = ["mail", "slack", "chrome", "figma", "spotify"] as const;
type AppKey = (typeof FALLING)[number];

/** Share of the ring's inner radius for an app of 1 GB. Chosen so that all five fit below the middle. */
const SCALE = 0.272;
const AIR = 0.018;

export interface Tile {
  key: AppKey;
  size: number;
  x: number;
  y: number;
  turn: number;
}

/** Where the water stands once 0, 1, 2… apps lie in it: 1 is the bottom, 0 the middle. */
const LEVELS = [1.08, 0.7, 0.62, 0.5, 0.38, 0] as const;

function sizes(): Record<AppKey, number> {
  const { apps } = sceneSnapshot("strained", 1, 0);
  const bytes = (key: AppKey) => {
    const row = apps.status === "ready" ? apps.rows.find((r) => r.key === key) : undefined;
    if (!row) throw new Error(`story: the demo has no app "${key}"`);
    return row.memoryBytes;
  };
  return Object.fromEntries(FALLING.map((key) => [key, SCALE * Math.sqrt(bytes(key) / 1024 ** 3)])) as Record<AppKey, number>;
}

const SIZE = sizes();

/** The first `count` apps, side by side at the bottom, each resting on the ring by its outer corner. */
function pile(count: number): Map<AppKey, { x: number; y: number; turn: number }> {
  const there = FALLING.slice(0, count);
  const row = SIDE_BY_SIDE.filter((key) => there.includes(key));
  const width = row.reduce((sum, key) => sum + SIZE[key], 0) + AIR * Math.max(0, row.length - 1);
  const places = new Map<AppKey, { x: number; y: number; turn: number }>();
  let left = -width / 2;
  for (const key of row) {
    const size = SIZE[key];
    const outer = Math.max(Math.abs(left), Math.abs(left + size));
    places.set(key, { x: left + size / 2, y: Math.sqrt(Math.max(0, 1 - outer ** 2)) - size / 2 - AIR, turn: 0 });
    left += size + AIR;
  }
  return places;
}

const PILES = FALLING.map((_, i) => pile(i + 1));

/** Share of the fall after which an app touches the water. */
const SPLASH = 0.5;

/** Every app at `s`. `above` is how far over the ring the screen begins. Fills `out`, one for each app. */
export function placeTiles(s: number, above: number, out: Tile[]): void {
  FALLING.forEach((key, i) => {
    const tile = (out[i] ??= { key, size: SIZE[key], x: 0, y: 0, turn: 0 });
    const own = PILES[i]?.get(key) ?? tile;
    const k = fallenAt(i, s);
    // Later apps push the ones that are already there aside.
    let { x, y } = own;
    let turn = 0;
    for (let later = i + 1; later < FALLING.length; later++) {
      const push = fallenAt(later, s);
      if (push <= 0) break;
      const next = PILES[later]?.get(key) ?? own;
      const k2 = ramp(push, SPLASH - 0.05, 1);
      turn += bump(push, SPLASH, SPLASH + 0.2, 1) * Math.sign(next.x - x || 1) * 0.16;
      x = lerp(x, next.x, k2);
      y = lerp(y, next.y, k2);
    }
    const start = -above - tile.size;
    const water = LEVELS[i] ?? 1;
    const down = clamp01(k / SPLASH);
    const sink = clamp01((k - SPLASH) / (1 - SPLASH));
    const surface = Math.min(y, water - tile.size / 2);
    tile.x = x;
    tile.y = k < SPLASH ? lerp(start, surface, down ** 2) : lerp(surface, y, 1 - (1 - sink) ** 3);
    tile.turn = turn + (i % 2 ? -1 : 1) * 0.35 * (1 - ramp(k, 0.1, 0.85));
  });
}

/** Height of the water at `s`: it rises as each app sinks into it. */
export function waterAt(s: number): number {
  let level: number = LEVELS[0];
  for (let i = 0; i < FALLING.length; i++) level = lerp(level, LEVELS[i + 1] ?? 0, ramp(fallenAt(i, s), SPLASH, 0.95));
  return level;
}

/** How hard the water was just hit (0 to 1). */
export function splashAt(s: number): number {
  let splash = 0;
  for (let i = 0; i < FALLING.length; i++) {
    splash = Math.max(splash, bump(fallenAt(i, s), SPLASH, SPLASH + 0.15, 1) * (i === FALLING.length - 1 ? 1 : 0.45));
  }
  return splash;
}

/** Half the angle by which the ring opens at the top to let an app through. */
export function gapAt(s: number, tiles: readonly Tile[]): number {
  let gap = 0;
  for (const [i, tile] of tiles.entries()) {
    const k = fallenAt(i, s);
    if (k <= 0 || k >= 1) continue;
    const reach = tile.size / 2 + 0.34;
    const open = 1 - ramp(Math.abs(tile.y + 1.13), reach, reach + 0.55);
    gap = Math.max(gap, open * Math.asin(Math.min(0.95, tile.size / 2 + 0.2)));
  }
  return gap;
}
