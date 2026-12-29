import { setStoryLevel } from "../icon";
import { drawStory } from "./draw";
import { buildGeometry, poseAt } from "./geometry";
import { contextOf, find, fitCanvas, isPrinting, type Place, readBox, readEnd, sceneEl } from "./page";
import { readPalette } from "./palette";
import { heatAt, levelAt, SCENE_IDS, SCENES, type SceneId } from "./timeline";
import { List } from "./wall";

/**
 * The still version (SPEC-0037 §3.2, rule 3): every scene is a screen of its own, drawn once at its
 * best moment. For reduced motion, and for windows too small to pin the story without cutting a text.
 */
export class Stills {
  private readonly stills: { id: SceneId; el: HTMLElement; ctx: CanvasRenderingContext2D }[];
  private readonly list = new List(find("#list"));
  private readonly observer: ResizeObserver;
  private readonly off = new AbortController();
  /** Noted while scrolling: once the window has changed, the scroll position means another scene. */
  private kept: Place = { scene: "hero", end: undefined };

  constructor() {
    this.stills = SCENE_IDS.map((id) => {
      const el = sceneEl(id);
      const canvas = document.createElement("canvas");
      canvas.ariaHidden = "true";
      el.prepend(canvas);
      return { id, el, ctx: contextOf(canvas) };
    });
    this.refresh();
    this.observer = new ResizeObserver(() => this.refresh());
    for (const { el } of this.stills) this.observer.observe(el);
    const { signal } = this.off;
    window.addEventListener("scroll", () => this.remember(), { passive: true, signal });
    for (const query of ["(prefers-color-scheme: dark)", "(forced-colors: active)"]) {
      matchMedia(query).addEventListener("change", () => this.refresh(), { signal });
    }
    this.remember();
  }

  place(): Place {
    return this.kept;
  }

  /** Notes the scene that fills most of the screen. The icon in the header shows its level. */
  private remember(): void {
    const middle = window.innerHeight / 2;
    const still = this.stills.find(({ el }) => el.getBoundingClientRect().bottom > middle);
    this.kept = { scene: still?.id ?? "bar", end: readEnd(middle) };
    setStoryLevel(still ? levelAt(SCENES[still.id].rest) : null);
  }

  goTo(id: SceneId): void {
    sceneEl(id).scrollIntoView({ behavior: "instant" });
  }

  refresh(): void {
    if (isPrinting()) return;
    const palette = readPalette();
    for (const { id, el, ctx } of this.stills) {
      const box = readBox(el, ctx.canvas);
      const { rest } = SCENES[id];
      fitCanvas(ctx, box.width, box.reach);
      const geometry = buildGeometry(box);
      el.style.setProperty("--heat", String(heatAt(rest)));
      drawStory(ctx, geometry, { s: rest, time: 0, life: 0, breath: 0, intro: 1, away: 0 }, palette);
      if (id !== "noise") continue;
      this.list.layout(geometry);
      this.list.render(geometry, poseAt(geometry, rest, 0, { x: 0, y: 0, unit: 1 }), rest);
    }
  }

  stop(): void {
    this.off.abort();
    this.observer.disconnect();
    for (const { el, ctx } of this.stills) {
      el.style.removeProperty("--heat");
      ctx.canvas.remove();
    }
  }
}
