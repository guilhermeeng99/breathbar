import { describe, expect, it } from "vitest";
import { createTranslator } from "@/lib/i18n";
import type { StorageDto } from "@/lib/ipc";
import { storageFigure, storageHeadline, storageUsedBytes } from "./storage";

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

describe("storageUsedBytes (SPEC-0025 §3.2)", () => {
  it.each([
    ["Finder's free", dto(494 * GB, 38 * GB, 22 * GB), 456 * GB],
    ["real free when it keeps the disk Critical", dto(494 * GB, 400 * GB, 3 * GB, { byRealFree: true }), 491 * GB],
    ["available > capacity", dto(494 * GB, 500 * GB, 10 * GB), 0],
    ["capacity 0", dto(0, 38 * GB, 22 * GB), 0],
  ])("%s", (_, input, expected) => {
    expect(storageUsedBytes(input)).toBe(expected);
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

describe("storageFigure (SPEC-0025 §3.2)", () => {
  const en = createTranslator("en");
  it.each([
    ["ok", dto(494 * GB, 38 * GB, 22 * GB), "456 GB", "ok", "All good"],
    ["low", dto(494 * GB, 20 * GB, 18 * GB, { level: "low" }), "474 GB", "strained", "Disk almost full"],
    ["critical by real free", dto(494 * GB, 400 * GB, 3 * GB, { level: "critical", byRealFree: true }), "491 GB", "critical", "Disk full"],
  ] as const)("%s", (_, input, used, level, words) => {
    const f = storageFigure(input, "en", en);
    expect(f).toMatchObject({ used, total: "494 GB", level });
    expect(f.label).toBe(`${used.replace("GB", "gigabytes")} of 494 gigabytes used, ${words}`);
  });
});
