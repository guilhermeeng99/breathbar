import type { Box, Rect } from "./geometry";
import { captionOpacity, SCENE_IDS, SCENES, type SceneId } from "./timeline";

/** What the story reads from the page: its elements, and the space the texts leave free. */

/** Air between a text and the edge of the window when deciding whether it fits. */
const EDGE = 12;
/** Room the drawing needs above or below a text that is not beside it. */
const DRAWING = 170;
/** The same for the menu bar of the last scene, which is always above its text. */
const MENU_BAR = 150;
/** Side by side or stacked: the query of story-screen.css, so the two can never disagree. */
const SIDE_BY_SIDE = "(width >= 640px) and (min-aspect-ratio: 21/20)";

/** Where the reader is: in a scene or, once the story scrolls away, where its end sits on screen. */
export interface Place {
  scene: SceneId;
  end: number | undefined;
}

export function find<T extends HTMLElement>(selector: string): T {
  const el = document.querySelector<T>(selector);
  if (!el) throw new Error(`story: ${selector} is missing`);
  return el;
}

export const sceneEl = (id: SceneId) => find(`[data-scene="${id}"]`);
export const captionEl = (id: SceneId) => find(`[data-scene="${id}"] .caption`);
export const headerHeight = () => find(".menubar").offsetHeight;
export const isStacked = () => !matchMedia(SIDE_BY_SIDE).matches;

/** On paper the page has another layout, for a moment. Nothing is measured or moved for it. */
export const isPrinting = () => matchMedia("print").matches;

/** Where the end of the story sits, in px from the top, if it has scrolled above `line`. */
export function readEnd(line: number): number | undefined {
  const { bottom } = find("#film").getBoundingClientRect();
  return bottom < line - 1 ? bottom : undefined;
}

/** Puts the end of the story back where it was after its height changed. */
export function restoreEnd(end: number): void {
  const { bottom } = find("#film").getBoundingClientRect();
  window.scrollBy({ top: bottom - end, behavior: "instant" });
}

export function contextOf(canvas: HTMLCanvasElement): CanvasRenderingContext2D {
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("story: no 2D canvas");
  return ctx;
}

/** Sizes the canvas in device pixels. This clears it: draw again right after. */
export function fitCanvas(ctx: CanvasRenderingContext2D, width: number, height: number): void {
  const dpr = Math.min(window.devicePixelRatio || 1, 3);
  ctx.canvas.width = Math.round(width * dpr);
  ctx.canvas.height = Math.round(height * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.font = "600 22px -apple-system, system-ui, sans-serif";
  ctx.textAlign = "center";
}

/** Offsets, not `getBoundingClientRect`: a text that is moving in is measured where it will stand. */
function rectOf({ offsetLeft: left, offsetTop: top, offsetWidth, offsetHeight }: HTMLElement): Rect {
  return { left, top, right: left + offsetWidth, bottom: top + offsetHeight };
}

/** A text that wraps is as wide as it may be. Where its longest line really ends, for the sentence. */
function inkOf(caption: HTMLElement): Rect {
  const rect = rectOf(caption);
  // Offsets again: they leave out where the words of the sentence are on their way.
  const ends = [...caption.querySelectorAll<HTMLElement>("h2 > span, p")].map((el) => el.offsetLeft + el.offsetWidth);
  return { ...rect, right: rect.left + Math.max(...ends) };
}

/** Measures `el`, the stage or one still screen with its canvas, and what the texts leave free in it. */
export function readBox(el: HTMLElement, canvas: HTMLCanvasElement): Box {
  const icon = find(".tray").getBoundingClientRect();
  return {
    width: el.clientWidth,
    height: el.clientHeight,
    reach: canvas.clientHeight,
    header: headerHeight(),
    stacked: isStacked(),
    rem: Number.parseFloat(getComputedStyle(document.documentElement).fontSize),
    // The header never scrolls away, so its place in the window is its place on the stage.
    icon: { x: icon.left + icon.width / 2, y: icon.top + icon.height / 2, size: icon.width },
    text: Object.fromEntries(
      SCENE_IDS.map((id) => [id, (id === "sentence" ? inkOf : rectOf)(captionEl(id))]),
    ) as Box["text"],
  };
}

/** Whether every text fits on one screen. If not, pinning would cut words nobody could reach. */
export function captionsFit(screen: number): boolean {
  const free = screen - headerHeight() - EDGE;
  const drawing = (id: SceneId) => (isStacked() ? DRAWING : id === "bar" ? MENU_BAR : EDGE);
  return SCENE_IDS.every((id) => captionEl(id).offsetHeight <= free - drawing(id));
}

/** Shows, hides and moves the texts. The first one is on the page before any script runs. */
export function showCaptions(s: number, stacked: boolean): void {
  for (const id of SCENE_IDS) {
    const el = sceneEl(id);
    const shown = captionOpacity(id, s);
    const leaving = s > SCENES[id].window[2];
    // The words of the sentence arrive by themselves. The text above the list comes from above it.
    const from = id === "sentence" ? 0 : id === "noise" && stacked ? -1 : 1;
    const shift = (1 - shown) * 28 * (leaving ? -1 : from);
    el.style.setProperty("--shown", shown.toFixed(3));
    el.style.setProperty("--shift", `${shift.toFixed(1)}px`);
    el.classList.toggle("is-shown", shown > 0.5);
  }
}
