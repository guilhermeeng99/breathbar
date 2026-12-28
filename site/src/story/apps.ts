import { type Geometry, INNER, type Pose } from "./geometry";
import type { Palette } from "./palette";
import { CULPRIT_APP, PROCESSES } from "./processes";
import { isClosing, rowMiddle, type Slice, sliceAt } from "./slices";
import type { Tile } from "./tiles";
import { bump, fallenAt, hushedAt, lerp, openedAt, othersAt, ramp, settledAt } from "./timeline";

/** Draws the open apps: in the ring, and dealt out over the list. */

/** The first row of each app in the list: there it arrives as one tile, and is dealt out from there. */
const FIRST_ROW = new Map<string, number>();
for (const [row, { app }] of PROCESSES.entries()) if (app && !FIRST_ROW.has(app)) FIRST_ROW.set(app, row);

const slice: Slice = { open: 0, wide: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 };

/** Side of a tile in the list, as the padding of the names in story-screen.css. */
const smallOf = (g: Geometry) => Math.min(16, g.wall.pitch * 0.62);

/** An app: a tile and its initial, `size` px wide, as in the demo's panel. */
function drawTile(ctx: CanvasRenderingContext2D, colors: Palette, key: string, x: number, y: number, size: number, turn = 0, edge = 0): void {
  const look = colors.tiles[key];
  if (!look || size < 1 || ctx.globalAlpha === 0) return;
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(turn);
  ctx.scale(size / 40, size / 40);
  ctx.fillStyle = look[0];
  ctx.beginPath();
  ctx.roundRect(-20, -20, 40, 40, 9);
  if (edge > 0) {
    // In px, whatever the size of the tile: cards on a table, not a smear.
    ctx.lineWidth = (edge * 80) / size;
    ctx.strokeStyle = colors.paper;
    ctx.stroke();
  }
  ctx.fill();
  ctx.fillStyle = colors.letter;
  ctx.fillText(look[1], 0, 8);
  ctx.restore();
}

/**
 * The apps in the ring. `scale`: px for one unit; `shown`: how much of their size is left. After the
 * list there is one again, the app to blame, and it grows as its rows close to one shape.
 */
export function drawTiles(ctx: CanvasRenderingContext2D, g: Geometry, pose: Pose, tiles: readonly Tile[], s: number, scale: number, shown: number, colors: Palette): void {
  const px = INNER * scale;
  const back = isClosing(s) ? settledAt(s, g.stacked) : 1;
  const others = othersAt(s);
  for (const [i, tile] of tiles.entries()) {
    if (fallenAt(i, s) <= 0) continue;
    const isCulprit = tile.key === CULPRIT_APP;
    ctx.globalAlpha = isCulprit ? 1 : others;
    drawTile(ctx, colors, tile.key, pose.x + tile.x * px, pose.y + tile.y * px, tile.size * px * shown * (isCulprit ? back : 1), tile.turn);
  }
  ctx.globalAlpha = 1;
}

/** Each app slides over to its first row as one tile; from there one goes to every row that opens. */
export function dealTiles(ctx: CanvasRenderingContext2D, g: Geometry, pose: Pose, tiles: readonly Tile[], s: number, colors: Palette): void {
  if (hushedAt(s) >= 1) return;
  const small = smallOf(g);
  const px = INNER * pose.unit;
  const over = ramp(openedAt(s), 0.04, 0.6);
  const column = g.wall.textLeft + small / 2;
  const middleOf = (row: number) => rowMiddle(g, pose, row, sliceAt(g, pose, s, row, slice));
  ctx.globalAlpha = 1 - hushedAt(s);
  for (let row = g.wall.count - 1; row >= 0; row--) {
    const tile = tiles.find((t) => t.key === PROCESSES[row]?.app);
    if (!tile) continue;
    const first = FIRST_ROW.get(tile.key) ?? row;
    const own = middleOf(row);
    const dealt = row === first ? 0 : ramp(slice.open, 0.78, 1);
    if (row !== first && dealt <= 0) continue;
    const y = lerp(lerp(pose.y + tile.y * px, middleOf(first), over), own, dealt);
    const x = lerp(pose.x + tile.x * px, column, over);
    drawTile(ctx, colors, tile.key, x, y, lerp(tile.size * px, small, over), 0, row === first ? bump(over, 0, 0.2, 1) * 2 : 0);
  }
  ctx.globalAlpha = 1;
}
