import { describe, expect, it } from "vitest";
import template from "../../index.html?raw";
import css from "../story-screen.css?raw";
import { FALLING, waterAt } from "./tiles";
import {
  captionOpacity,
  closedAt,
  fallenAt,
  FILM_END,
  gatheredAt,
  heatAt,
  hushedAt,
  levelAt,
  litAt,
  movedAt,
  MOVES,
  openedAt,
  pulledAt,
  saidAt,
  SCENE_IDS,
  SCENES,
  settledAt,
  spokenAt,
} from "./timeline";

const moments = Array.from({ length: Math.round(FILM_END * 100) + 1 }, (_, i) => i / 100);

describe("the texts (SPEC-0037 AC-1)", () => {
  it.each(SCENE_IDS)("shows only %s where it rests", (id) => {
    const shown = SCENE_IDS.map((other) => captionOpacity(other, SCENES[id].rest));
    expect(shown).toEqual(SCENE_IDS.map((other) => (other === id ? 1 : 0)));
  });

  it("never has two of them on the screen", () => {
    const crowded = moments.filter((s) => SCENE_IDS.filter((id) => captionOpacity(id, s) > 0).length > 1);
    expect(crowded).toEqual([]);
  });

  // The stage is as tall as the smallest screen of a phone. Once the address bar has hidden there is
  // more to see: it had another colour, and the list was cut in the middle of a row.
  it("paints a phone's screen to its end when the address bar hides, and measures without it", () => {
    const rule = (selector: string) => css.split(`\n${selector} {`)[1]?.split("}")[0] ?? "";
    expect(rule(".motion #film")).toMatch(/background: color-mix\(.*var\(--heat/);
    expect(rule(".motion #drawing")).toContain("height: 100lvh;");
    expect(rule(".motion #stage")).toContain("height: 100svh;");
    expect(rule(".motion #stage")).not.toMatch(/background|overflow/);
  });

  it("agrees with the page and its style sheet on when a scene rests and the story ends", () => {
    const rests = [...template.matchAll(/data-scene="(\w+)" data-rest="([\d.]+)"/g)].map(([, id, rest]) => [id, Number(rest)]);
    expect(rests).toEqual(SCENE_IDS.map((id) => [id, SCENES[id].rest]));
    expect(css).toContain(`var(--film-end, ${FILM_END})`);
  });
});

describe("what happens (SPEC-0037 §3.1)", () => {
  it("rests when nothing is on its way", () => {
    for (const id of SCENE_IDS) {
      const { rest } = SCENES[id];
      const under = [
        ...FALLING.map((_, i) => fallenAt(i, rest)),
        ...[openedAt, litAt, hushedAt, gatheredAt, closedAt, pulledAt].map((at) => at(rest)),
        ...[spokenAt, settledAt, saidAt].flatMap((at) => [at(rest, true), at(rest, false)]),
        ...(Object.keys(MOVES) as (keyof typeof MOVES)[]).map((to) => movedAt(to, rest)),
      ];
      expect(under.filter((k) => k !== 0 && k !== 1), id).toEqual([]);
    }
  });

  it.each([[true], [false]])("goes from the list to the ring one thing at a time (stacked: %s)", (stacked) => {
    const begins = (at: (s: number) => number) => moments.find((s) => at(s) > 0) ?? NaN;
    const ends = (at: (s: number) => number) => moments.find((s) => at(s) >= 1) ?? NaN;
    const words = (s: number) => spokenAt(s, stacked);
    const tile = (s: number) => settledAt(s, stacked);
    const said = (s: number) => saidAt(s, stacked);
    // The other rows are gone before a marked one moves, and before a word leaves its row.
    expect(ends(hushedAt)).toBeLessThan(begins(gatheredAt));
    expect(ends(hushedAt)).toBeLessThanOrEqual(begins(words));
    // The bars are one shape before the ring closes over it, and before the rest of the sentence.
    expect(ends(gatheredAt)).toBeLessThanOrEqual(begins(closedAt) + 0.011);
    expect(begins(said)).toBeGreaterThan(ends(gatheredAt));
    // Where the words must pass over the ring, the app waits until they have.
    if (stacked) expect(tile(5.1)).toBeLessThan(0.05);
    expect(ends(said)).toBeLessThan(SCENES.sentence.rest);
    expect(ends(tile)).toBeLessThan(SCENES.sentence.rest);
  });

  it("is under strain from the last app until that app leaves", () => {
    const levels = SCENE_IDS.map((id) => levelAt(SCENES[id].rest));
    expect(levels).toEqual(["ok", "strained", "strained", "strained", "ok", "ok"]);
    expect(moments.filter((s, i) => i > 0 && levelAt(s) !== levelAt(moments[i - 1] ?? 0))).toHaveLength(2);
  });

  it("has the shape and the colour of the level: half full and warm, or not", () => {
    for (const id of SCENE_IDS) {
      const { rest } = SCENES[id];
      const strained = levelAt(rest) === "strained";
      expect(heatAt(rest)).toBe(strained ? 1 : 0);
      if (strained) expect(waterAt(rest)).toBe(0);
      else expect(waterAt(rest)).toBeGreaterThan(0.3);
    }
  });
});
