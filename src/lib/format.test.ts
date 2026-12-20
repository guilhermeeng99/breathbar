import { afterEach, describe, expect, it, vi } from "vitest";
import { formatDisk, formatMemory, formatPercent, spokenSize } from "./format";
import vectors from "./format-vectors.json";
import { createTranslator } from "./i18n";

type ByteCase = [number, string, string];

afterEach(() => vi.restoreAllMocks());

describe("format.ts against format-vectors.json (AC-16)", () => {
  it.each(vectors.disk as ByteCase[])("disk %d", (bytes, pt, en) => {
    expect(formatDisk(bytes, "pt-BR")).toBe(pt);
    expect(formatDisk(bytes, "en")).toBe(en);
  });

  it.each(vectors.memory as ByteCase[])("memory %d", (bytes, pt, en) => {
    expect(formatMemory(bytes, "pt-BR")).toBe(pt);
    expect(formatMemory(bytes, "en")).toBe(en);
  });

  it.each(vectors.percent as [number | null, string][])("percent %s", (pct, text) => {
    expect(formatPercent(pct ?? Number.NaN)).toBe(text);
  });

  it("formatPercent takes one argument", () => {
    expect(formatPercent.length).toBe(1);
  });
});

describe("spokenSize (AC-16)", () => {
  const pt = createTranslator("pt-BR");
  const en = createTranslator("en");

  it.each([
    ["6,1 GB", "6,1 gigabytes"],
    ["350 MB", "350 megabytes"],
    ["1,2 TB", "1,2 terabytes"],
    [formatDisk(1_000_000, "pt-BR"), "1 megabyte"],
  ])("pt-BR %s", (text, spoken) => {
    expect(spokenSize(text, pt)).toBe(spoken);
  });

  it("en", () => {
    expect(spokenSize("6.1 GB", en)).toBe("6.1 gigabytes");
  });

  it("returns unknown text unchanged and logs once", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    expect(spokenSize("12%", en)).toBe("12%");
    expect(error).toHaveBeenCalledTimes(1);
  });
});
