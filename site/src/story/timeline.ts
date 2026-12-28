import type { Level } from "@/lib/ipc";

/**
 * The story's clock (SPEC-0037 §3.1). Everything here is a pure function of `s`, the
 * scroll position in screens, so scrolling back plays the story in reverse for free.
 */

export const SCENE_IDS = ["hero", "load", "noise", "sentence", "breathe", "bar"] as const;
export type SceneId = (typeof SCENE_IDS)[number];

interface Scene {
  /** The text: starts to show, fully shown, starts to leave, gone. */
  window: readonly [number, number, number, number];
  /** Where the scene reads best: for keyboard focus and the still layout. */
  rest: number;
}

export const SCENES: Record<SceneId, Scene> = {
  hero: { window: [-2, -1, 0.22, 0.44], rest: 0 },
  load: { window: [0.85, 1.1, 2.45, 2.65], rest: 2.4 },
  noise: { window: [3.25, 3.5, 3.95, 4.15], rest: 3.8 },
  sentence: { window: [4.41, 4.43, 5.8, 6], rest: 5.6 },
  breathe: { window: [6.5, 6.75, 7.2, 7.4], rest: 7.1 },
  bar: { window: [7.75, 8, 98, 99], rest: 8.2 },
};

/** Scroll length of the story, in screens. The stage unpins after it. */
export const FILM_END = SCENES.bar.rest;

export const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
export const lerp = (a: number, b: number, k: number) => a + (b - a) * k;

/** 0 before `from`, 1 after `to`, eased in between. */
export function ramp(x: number, from: number, to: number): number {
  const k = clamp01((x - from) / (to - from));
  return k * k * (3 - 2 * k);
}

/** Rises from `a` to `b`, then falls until `c`. */
export const bump = (x: number, a: number, b: number, c: number) => ramp(x, a, b) * (1 - ramp(x, b, c));

/** Opacity of a scene's text at `s`. */
export function captionOpacity(id: SceneId, s: number): number {
  const [a, b, c, d] = SCENES[id].window;
  return ramp(s, a, b) * (1 - ramp(s, c, d));
}

/** When each app starts to fall and when it lies still, in the order of `FALLING` (tiles.ts). */
const DROPS: readonly (readonly [number, number])[] = [
  [0.85, 1.2],
  [1.05, 1.4],
  [1.25, 1.6],
  [1.45, 1.8],
  [1.85, 2.3],
];
/** Google Chrome, the last one in, leaves the way it came. */
const LEAVES = [6.2, 6.75] as const;

/** How far app `i` has fallen, 0 (not here yet) to 1 (at rest in the ring). */
export function fallenAt(i: number, s: number): number {
  const [from, to] = DROPS[i] ?? [0, 0];
  const fallen = clamp01((s - from) / (to - from));
  return i === DROPS.length - 1 ? fallen * (1 - clamp01((s - LEAVES[0]) / (LEAVES[1] - LEAVES[0]))) : fallen;
}

/** From this much of its fall on, the last app is what makes the level change. */
export const STRAINS_AT = 0.62;

/** The level of the story's computer, as the icon in the header shows it. */
export const levelAt = (s: number): Level => (fallenAt(DROPS.length - 1, s) > STRAINS_AT ? "strained" : "ok");

/** The ring from its place in one scene to the next. The list has no ring, so it can jump there. */
export const MOVES = { load: [0.3, 0.95], breathe: [5.9, 6.4], bar: [7.3, 8] } as const;
export const movedAt = (to: keyof typeof MOVES, s: number) => ramp(s, MOVES[to][0], MOVES[to][1]);

/** The ring cut into the lines of the list (0 to 1), and the list gathered into the ring again. */
export const openedAt = (s: number) => clamp01((s - 2.6) / 0.85);
export const litAt = (s: number) => clamp01((s - 3.98) / 0.42);
export const gatheredAt = (s: number) => clamp01((s - 4.42) / 0.72);
/**
 * The name and the total on their way from the ring to the sentence, and then the words around them.
 * With the text below the drawing they wait until the list is out of their way.
 */
const SPEECH = { beside: [4.74, 5.24], stacked: [4.9, 5.32] } as const;
const speech = (stacked: boolean) => SPEECH[stacked ? "stacked" : "beside"];
export const spokenAt = (s: number, stacked: boolean) => {
  const [from, to] = speech(stacked);
  return clamp01((s - from) / (to - from));
};
export const saidAt = (s: number, stacked: boolean) => ramp(s, speech(stacked)[1] - 0.08, speech(stacked)[1] + 0.16);

/** How far the screen has taken the warm colour of "Under strain". */
export const heatAt = (s: number) => ramp(fallenAt(DROPS.length - 1, s), STRAINS_AT, 1);
