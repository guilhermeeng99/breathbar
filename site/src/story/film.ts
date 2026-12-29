import { setStoryLevel } from "../icon";
import { drawStory, type Moment } from "./draw";
import { buildGeometry, type Geometry, type Pose, poseAt, risenAt } from "./geometry";
import {
  contextOf,
  find,
  fitCanvas,
  isPrinting,
  type Place,
  readBox,
  readEnd,
  restoreEnd,
  sceneEl,
  showCaptions,
} from "./page";
import { type Palette, readPalette } from "./palette";
import {
  captionOpacity,
  clamp01,
  FILM_END,
  heatAt,
  lerp,
  levelAt,
  movedAt,
  ramp,
  SCENE_IDS,
  SCENES,
  type SceneId,
} from "./timeline";
import { waterAt } from "./tiles";
import { List } from "./wall";
import { Words } from "./words";

/**
 * The moving version (SPEC-0037 §3.2): one pinned stage and one eased scroll value that drives
 * the drawing, the texts, the list and the icon in the header.
 */
const FOLLOW_MS = 120;
const LIFE_MS = 450;
/** The breath goes on this long after the last input, then fades: about 4 s in all. */
const AWAKE_MS = 2400;
const INTRO_MS = 1600;
/** Seconds for one breath, with all the room and with none. */
const CALM = 4.6;
const PANT = 1.1;
const TAU = Math.PI * 2;

export class Film {
  private readonly track = find("#film");
  private readonly stage = find("#stage");
  private readonly tray = find(".tray");
  private readonly ctx = contextOf(find<HTMLCanvasElement>("#drawing"));
  private readonly list = new List(find("#list"));
  private readonly words = new Words(find('[data-scene="sentence"] h2'));
  private readonly pose: Pose = { x: 0, y: 0, unit: 1 };
  private readonly moment: Moment = { s: 0, time: 0, life: 1, breath: 0, intro: 0, away: 0 };
  private palette: Palette = readPalette();
  private geometry: Geometry;
  private last = 0;
  private activeAt = performance.now();
  private raf = 0;
  private visible = true;
  private ratio = window.devicePixelRatio;
  /** Screens scrolled into the film, and where its end sits once it scrolls away: a resize restores them. */
  private kept: { s: number; end: number | undefined } = { s: 0, end: undefined };
  private readonly off = new AbortController();
  private readonly observers: { disconnect(): void }[] = [];

  constructor() {
    this.track.style.setProperty("--film-end", String(FILM_END));
    this.geometry = this.measure();
    this.remember();
    this.moment.s = this.kept.s;
    if (this.kept.s > 0) this.moment.intro = 1;
    this.listen();
    // Now, not on the first frame: a tab opened in the background gets no frames at all.
    this.render();
    this.wake();
  }

  private measure(): Geometry {
    const box = readBox(this.stage, this.ctx.canvas);
    fitCanvas(this.ctx, box.width, box.reach);
    const geometry = buildGeometry(box);
    this.list.layout(geometry);
    this.words.measure(this.stage, this.list.cells(geometry));
    return geometry;
  }

  private goal(): number {
    const top = this.track.getBoundingClientRect().top;
    return Math.min(FILM_END, Math.max(0, -top / Math.max(1, this.stage.clientHeight)));
  }

  /** Px the stage has scrolled away. Never eased: the big menu bar moves with the page itself. */
  private away(): number {
    const { end } = this.kept;
    return end === undefined ? 0 : Math.max(0, this.geometry.height - end);
  }

  /** Notes where the reader is, unless the window has just changed and nothing is measured yet. */
  private remember(): void {
    if (this.stage.clientHeight !== this.geometry.height || isPrinting()) return;
    this.kept = { s: this.goal(), end: readEnd(this.stage.clientHeight) };
  }

  /** Measures again and keeps the reader where they were: a screen of scroll has a new length. */
  refresh(): void {
    if (isPrinting()) return;
    const { s, end } = this.kept;
    const moved = this.stage.clientHeight !== this.geometry.height;
    this.ratio = window.devicePixelRatio;
    this.geometry = this.measure();
    if (moved && s > 0) {
      if (end !== undefined) restoreEnd(end);
      else this.scrollToScreen(s);
      this.moment.s = this.goal();
    }
    this.remember();
    // In the same frame: resizing the canvas has just wiped it.
    this.render();
    this.wake();
  }

  private listen(): void {
    const { signal } = this.off;
    const onResize = new ResizeObserver(() => this.refresh());
    onResize.observe(this.stage);
    onResize.observe(this.ctx.canvas);
    const onView = new IntersectionObserver(([entry]) => {
      this.visible = entry?.isIntersecting ?? true;
      // No frames are drawn out of sight: whoever comes back finds the scene that is there.
      if (!this.visible) this.moment.s = this.goal();
      this.render();
      this.wake();
    });
    onView.observe(this.stage);
    this.observers.push(onResize, onView);
    const onMove = () => this.wake();
    window.addEventListener("scroll", () => { this.remember(); this.wake(); }, { passive: true, signal });
    document.addEventListener("visibilitychange", onMove, { signal });
    if (matchMedia("(hover: hover) and (pointer: fine)").matches) {
      this.stage.addEventListener("pointermove", onMove, { passive: true, signal });
    }
    for (const query of ["(prefers-color-scheme: dark)", "(forced-colors: active)"]) {
      matchMedia(query).addEventListener("change", () => this.recolour(), { signal });
    }
    // On paper the words of the sentence stand in it, wherever they are on the screen.
    window.addEventListener("beforeprint", () => this.words.stop(), { signal });
    window.addEventListener("afterprint", () => this.render(), { signal });
    this.stage.addEventListener("focusin", (e) => this.showFocused(e), { signal });
  }

  private recolour(): void {
    this.palette = readPalette();
    this.render();
  }

  place(): Place {
    const begun = SCENE_IDS.filter((id) => SCENES[id].window[0] <= this.kept.s);
    return { scene: begun.at(-1) ?? "hero", end: this.kept.end };
  }

  stop(): void {
    this.off.abort();
    for (const observer of this.observers) observer.disconnect();
    cancelAnimationFrame(this.raf);
    this.words.stop();
    this.tray.style.opacity = "";
  }

  goTo(id: SceneId): void {
    this.scrollToScreen(SCENES[id].rest);
    // A jump lands on the finished scene instead of racing through the ones in between.
    this.moment.s = this.goal();
  }

  private scrollToScreen(s: number): void {
    const top = window.scrollY + this.track.getBoundingClientRect().top;
    window.scrollTo({ top: top + s * this.stage.clientHeight, behavior: "instant" });
  }

  /** A link of a scene that is not on screen got the keyboard's focus: go there. */
  private showFocused(e: FocusEvent): void {
    const target = e.target as HTMLElement;
    const id = SCENE_IDS.find((name) => sceneEl(name).contains(target));
    if (id && target.matches("a:focus-visible") && captionOpacity(id, this.goal()) < 0.9) this.goTo(id);
  }

  private wake(): void {
    this.activeAt = performance.now();
    // Moved to a screen with another pixel density: same size, but the drawing would blur.
    if (this.ratio !== window.devicePixelRatio) this.refresh();
    if (this.raf || !this.visible || document.hidden) return;
    this.last = performance.now();
    this.raf = requestAnimationFrame((now) => this.frame(now));
  }

  private frame(now: number): void {
    const m = this.moment;
    const dt = Math.min(50, Math.max(0, now - this.last));
    this.last = now;
    const goal = this.goal();
    m.s += (goal - m.s) * (1 - Math.exp(-dt / FOLLOW_MS));
    if (Math.abs(goal - m.s) < 0.0005) m.s = goal;
    const awake = now - this.activeAt < AWAKE_MS ? 1 : 0;
    m.life += (awake - m.life) * (1 - Math.exp(-dt / LIFE_MS));
    m.intro = clamp01(m.intro + dt / INTRO_MS);
    m.time += dt / 1000;
    m.breath += ((dt / 1000) * TAU) / lerp(PANT, CALM, ramp(waterAt(m.s), 0, 0.6));
    this.render();
    if (m.life > 0.3) this.list.flicker(m.time, m.s);
    const settled = m.s === goal && m.life < 0.005 && m.intro === 1;
    const rest = settled || !this.visible || document.hidden;
    this.raf = rest ? 0 : requestAnimationFrame((next) => this.frame(next));
  }

  private render(): void {
    const { s } = this.moment;
    this.moment.away = this.away();
    drawStory(this.ctx, this.geometry, this.moment, this.palette);
    const pose = poseAt(this.geometry, s, this.moment.away, this.pose);
    this.list.render(this.geometry, pose, s);
    this.words.render(this.geometry, pose, s);
    showCaptions(s, this.geometry.stacked);
    this.track.style.setProperty("--heat", heatAt(s).toFixed(3));
    this.showIcon(s);
  }

  /** The icon in the header follows the story, and makes room while the ring is on its way to it. */
  private showIcon(s: number): void {
    const { geometry, visible, moment } = this;
    const past = !visible || moment.away > geometry.height * 0.4;
    setStoryLevel(past ? null : levelAt(s));
    // The header has no background of its own until the big menu bar has passed behind it.
    document.documentElement.toggleAttribute("data-past", !visible || moment.away >= geometry.strip.bottom);
    const landed = !visible || risenAt(geometry, moment.away) >= 1;
    const shown = landed ? 1 : 1 - ramp(movedAt("bar", s), 0, 0.12);
    this.tray.style.opacity = shown === 1 ? "" : shown.toFixed(3);
  }
}
