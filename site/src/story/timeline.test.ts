import { describe, expect, it } from "vitest";
import template from "../../index.html?raw";
import css from "../story.css?raw";
import { FALLING, waterAt } from "./tiles";
import {
  captionOpacity,
  fallenAt,
  FILM_END,
  gatheredAt,
  heatAt,
  levelAt,
  movedAt,
  MOVES,
  openedAt,
  saidAt,
  SCENE_IDS,
  SCENES,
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
        openedAt(rest),
        gatheredAt(rest),
        spokenAt(rest, true),
        spokenAt(rest, false),
        saidAt(rest, true),
        saidAt(rest, false),
        ...(Object.keys(MOVES) as (keyof typeof MOVES)[]).map((to) => movedAt(to, rest)),
      ];
      expect(under.filter((k) => k !== 0 && k !== 1), id).toEqual([]);
    }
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
