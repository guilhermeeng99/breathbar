import { describe, expect, it } from "vitest";
import { createTranslator } from "@/lib/i18n";
import { elapsed, formatDuration } from "./duration";

const pt = createTranslator("pt-BR");
const en = createTranslator("en");

describe("formatDuration (AC-6)", () => {
  it.each([
    [0, "menos de 1 min", "less than 1 min"],
    [59, "menos de 1 min", "less than 1 min"],
    [60, "1 min", "1 min"],
    [3_599, "59 min", "59 min"],
    [3_600, "1 h", "1 h"],
    [86_399, "23 h", "23 h"],
    [86_400, "1 dia", "1 day"],
    [172_799, "1 dia", "1 day"],
    [172_800, "2 dias", "2 days"],
  ])("%i s", (seconds, ptText, enText) => {
    expect(formatDuration(seconds, pt)).toBe(ptText);
    expect(formatDuration(seconds, en)).toBe(enText);
  });

  it("a negative elapsed reads as less than a minute", () => {
    const s = elapsed(1_800_000_100, 1_800_000_000);
    expect(s).toBe(0);
    expect(formatDuration(s, pt)).toBe("menos de 1 min");
    expect(formatDuration(-5, en)).toBe("less than 1 min");
  });

  it("elapsed counts from the snapshot time", () => {
    expect(elapsed(1_800_000_000 - 240, 1_800_000_000)).toBe(240);
  });
});
