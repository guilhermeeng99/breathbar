import { createTranslator } from "@/lib/i18n";
import type { Level } from "@/lib/ipc";

/**
 * Breathbar's icon in the header. The story owns its level while it is on screen, the demo after
 * that (SPEC-0037 §3.2, rule 8): two parts of the page, one icon.
 */
const root = document.documentElement;
const t = createTranslator("en");

let story: Level | null = null;
let demo: Level | null = null;
let hover = "";

function show() {
  const level = story ?? demo;
  if (level === null) return;
  root.dataset.level = level;
  const tray = document.querySelector<HTMLElement>(".tray");
  if (!tray) return;
  tray.setAttribute("aria-label", t("tray.a11y.ok", { verdict: t(`tray.level.${level}`) }));
  // The text on hover is about the demo's computer.
  tray.title = story === null ? hover : "";
}

/** `null`: the story is over, or there is none. */
export function setStoryLevel(level: Level | null) {
  if (level === story) return;
  story = level;
  show();
}

export function setDemoLevel(level: Level, hoverText: string) {
  demo = level;
  hover = hoverText;
  show();
}
