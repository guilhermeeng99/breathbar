import { describe, expect, it } from "vitest";
import { createTranslator } from "@/lib/i18n";
import type { StorageDto } from "@/lib/ipc";
import { meterText, storageHeadline, storageSegments } from "./storage";

const GB = 1_000_000_000;

function dto(capacity: number, available: number, realFree: number, extra: Partial<StorageDto> = {}): StorageDto {
  return {
    capacity,
    available,
    realFree,
    forecastDays: null,
    level: "ok",
    byRealFree: false,
    access: { fda: "unknown", awaitingGrant: false, scanned: false, places: [], blockedCount: 0 },
    scan: { running: false, lastAttemptUnix: null, failed: false, result: null },
    ...extra,
  };
}

describe("storageSegments (AC-3)", () => {
  it.each([
    ["typical", dto(494 * GB, 38 * GB, 22 * GB), { used: 456 * GB, purgeable: 16 * GB, free: 22 * GB }],
    ["realFree > available", dto(494 * GB, 38 * GB, 40 * GB), { used: 456 * GB, purgeable: 0, free: 38 * GB }],
    ["available > capacity", dto(494 * GB, 500 * GB, 10 * GB), { used: 0, purgeable: 484 * GB, free: 10 * GB }],
    ["capacity 0", dto(0, 38 * GB, 22 * GB), { used: 0, purgeable: 0, free: 0 }],
  ])("%s", (_, input, expected) => {
    const seg = storageSegments(input);
    expect(seg).toEqual(expected);
    expect(seg.used + seg.purgeable + seg.free).toBe(Math.max(0, input.capacity));
  });
});

describe("storageHeadline (AC-3)", () => {
  it("byRealFree with real free below available → realFree", () => {
    expect(storageHeadline(dto(494 * GB, 400 * GB, 3 * GB, { byRealFree: true }))).toEqual({
      kind: "realFree",
      bytes: 3 * GB,
    });
  });

  it.each([12, 13])("byRealFree with available 12 GB and real free %i GB → available", (real) => {
    expect(storageHeadline(dto(494 * GB, 12 * GB, real * GB, { byRealFree: true }))).toEqual({
      kind: "available",
      bytes: 12 * GB,
    });
  });

  it("not byRealFree → available", () => {
    expect(storageHeadline(dto(494 * GB, 400 * GB, 3 * GB))).toEqual({ kind: "available", bytes: 400 * GB });
  });
});

describe("meterText (AC-5)", () => {
  const s = dto(494_332_366_848, 38_400_000_000, 22_000_000_000);
  it.each([
    [
      "pt-BR",
      "455 gigabytes usados (92%), 16 gigabytes que o macOS libera sozinho, 22 gigabytes livres agora, de 494 gigabytes",
      ". Disco quase cheio",
    ],
    [
      "en",
      "455 gigabytes used (92%), 16 gigabytes that macOS frees on its own, 22 gigabytes free right now, of 494 gigabytes",
      ". Disk almost full",
    ],
  ] as const)("%s", (locale, text, low) => {
    const t = createTranslator(locale);
    expect(meterText(s, locale, t)).toBe(text);
    expect(meterText({ ...s, level: "low" }, locale, t)).toBe(text + low);
  });
});
