import { type Geometry, OUTER, type Pose } from "./geometry";
import type { Palette } from "./palette";
import { lerp, pulledAt, ramp } from "./timeline";

/**
 * The big menu bar of the last scene (SPEC-0037 §3.1): the header of the page, pulled down until it
 * is a drawing. The ring stands in it between plain neighbours that belong to no system: a wireless
 * signal, a battery and the time. Lengths are in outer radii of the ring.
 */
const NEIGHBOUR_PEN = 0.17;
/** They are a little smaller than the ring, which is what this scene is about. */
const NEIGHBOUR_SIZE = 0.82;
const TAU = Math.PI * 2;

function drawWifi(ctx: CanvasRenderingContext2D): void {
  ctx.beginPath();
  ctx.arc(0, 0.5, 0.15, 0, TAU);
  ctx.fill();
  for (const radius of [0.5, 0.95]) {
    ctx.beginPath();
    ctx.arc(0, 0.5, radius, -Math.PI * 0.75, -Math.PI * 0.25);
    ctx.stroke();
  }
}

function drawBattery(ctx: CanvasRenderingContext2D): void {
  ctx.beginPath();
  ctx.roundRect(-0.9, -0.46, 1.62, 0.92, 0.26);
  ctx.stroke();
  ctx.beginPath();
  ctx.roundRect(-0.68, -0.24, 0.86, 0.48, 0.09);
  ctx.fill();
  ctx.beginPath();
  ctx.roundRect(0.88, -0.17, 0.12, 0.34, 0.06);
  ctx.fill();
}

function drawClock(ctx: CanvasRenderingContext2D): void {
  // Letters have no size in units: the font is set in px of a scale that is undone again.
  ctx.scale(0.01, 0.01);
  ctx.font = "600 124px -apple-system, system-ui, sans-serif";
  ctx.textAlign = "right";
  ctx.fillText("9:41", 0, 44);
}

/**
 * The bar and the neighbours of the ring, which make room for it while it is still large. `away`: px
 * the stage has scrolled away.
 */
export function drawMenuBar(ctx: CanvasRenderingContext2D, g: Geometry, ring: Pose, s: number, away: number, colors: Palette): void {
  const { strip, width, header } = g;
  const pulled = pulledAt(s);
  if (pulled <= 0) return;
  const bottom = lerp(header, strip.bottom, ramp(pulled, 0.08, 1));
  ctx.save();
  ctx.globalAlpha = ramp(pulled, 0, 0.12);
  ctx.fillStyle = colors.bar;
  ctx.fillRect(0, 0, width, bottom);
  ctx.fillStyle = colors.line;
  ctx.fillRect(0, bottom - 1, width, 1);
  // Like the apps, the neighbours pass behind the header, not through its links.
  ctx.beginPath();
  ctx.rect(0, header + away, width, strip.bottom);
  ctx.clip();
  ctx.fillStyle = ctx.strokeStyle = colors.neighbour;
  ctx.lineWidth = NEIGHBOUR_PEN;
  ctx.lineCap = "round";
  const pushed = Math.max(0, ring.unit * OUTER - strip.outer);
  const left = Math.min(0, ring.x - strip.ring - pushed);
  const right = Math.max(0, ring.x - strip.ring + pushed);
  const y = strip.middle + bottom - strip.bottom;
  const put = (x: number, draw: (ctx: CanvasRenderingContext2D) => void) => {
    ctx.save();
    ctx.translate(x, y);
    ctx.scale(strip.outer * NEIGHBOUR_SIZE, strip.outer * NEIGHBOUR_SIZE);
    draw(ctx);
    ctx.restore();
  };
  put(strip.wifi + left, drawWifi);
  put(strip.battery + right, drawBattery);
  put(strip.clock + right, drawClock);
  ctx.restore();
}
