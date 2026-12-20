import { describe, expect, it } from "vitest";
import { createTranslator } from "@/lib/i18n";
import type { HealthReportDto, ProcessRowDto } from "@/lib/ipc";
import { apps, GIB, MB, row } from "@/test/top-apps-data";
import {
  barFractions,
  barMax,
  cpuLevel,
  defaultDimension,
  iconKeys,
  meterText,
  moreText,
  others,
  othersCountText,
  othersText,
  processList,
  systemText,
  topRows,
  valueText,
  visibleRows,
} from "./top-apps";

const pt = createTranslator("pt-BR");
const en = createTranslator("en");

const health = (dimensions: string[]): HealthReportDto =>
  ({
    verdict: dimensions.length ? "strained" : "ok",
    sinceUnix: 1,
    reasons: dimensions.map((dimension) => ({ dimension })),
  }) as HealthReportDto;

describe("cpuLevel (AC-7)", () => {
  it.each([
    [9.4, "low"],
    [9.5, "medium"],
    [39, "medium"],
    [39.4, "medium"],
    [39.5, "high"],
    [40, "high"],
    [0, "low"],
    [Number.NaN, "low"],
  ] as const)("%s → %s", (pct, level) => {
    expect(cpuLevel(pct)).toBe(level);
  });
});

describe("defaultDimension (AC-8)", () => {
  it.each([
    [["cpu", "memory"], "cpu"],
    [["memory", "cpu"], "memory"],
    [["storage"], "memory"],
    [["thermal"], "memory"],
    [["uptime"], "memory"],
    [[], "memory"],
  ] as const)("%j → %s", (dims, want) => {
    expect(defaultDimension(health([...dims]))).toBe(want);
  });

  it("is memory with no reasons", () => {
    expect(defaultDimension({ verdict: "ok", sinceUnix: 1, reasons: [] })).toBe("memory");
  });
});

describe("rows (AC-8)", () => {
  it("takes the first five of each order", () => {
    expect(topRows(apps(), "memory").map((r) => r.key)).toEqual(["a", "b", "c", "d", "e"]);
    expect(topRows(apps(), "cpu").map((r) => r.key)).toEqual(["h", "g", "f", "e", "d"]);
  });

  it("frozen rows keep order, take fresh data and keep missing rows", () => {
    const frozen = [row("c", 1, 1), row("gone", 7 * MB, 3), row("a", 1, 1)];
    const got = visibleRows(apps(), "memory", frozen);
    expect(got.map((r) => r.key)).toEqual(["c", "gone", "a"]);
    expect(got[0]?.memoryBytes).toBe(600 * MB);
    expect(got[1]?.memoryBytes).toBe(7 * MB);
  });

  it("asks icons for both orders' first five, bundles only, once each", () => {
    const a = apps();
    a.rows = a.rows.map((r) => (r.key === "a" ? { ...r, hasIcon: false } : r));
    expect(iconKeys(a)).toEqual(["b", "c", "d", "e", "h", "g", "f"]);
  });
});

describe("Outros apps (AC-8)", () => {
  it("is total − five, with the count", () => {
    expect(others(apps(), "memory")).toEqual({ value: 5000 * MB - (800 + 700 + 600 + 500 + 400) * MB, count: 15 });
    expect(others(apps(), "cpu")).toEqual({ value: 150 - (35 + 30 + 25 + 20 + 15), count: 15 });
  });

  it("is hidden at appCount ≤ 5 and singular at 6", () => {
    expect(others(apps({ appCount: 5 }), "memory")).toBeNull();
    const six = others(apps({ appCount: 6 }), "memory");
    expect(six?.count).toBe(1);
    expect(othersCountText(1, pt)).toBe("1 outro app");
    expect(othersCountText(23, pt)).toBe("23 outros apps");
    expect(othersCountText(2, en)).toBe("2 other apps");
  });

  it("aggregate CPU rows have no level word", () => {
    expect(othersText(45, "cpu", "pt-BR")).toBe("45%");
    expect(systemText(apps(), "cpu", "pt-BR", pt)).toBe("cerca de 5%");
    expect(systemText(apps(), "cpu", "en", en)).toBe("about 5%");
  });
});

describe("macOS (sistema) (AC-8)", () => {
  it("memory is always present, unmeasured when it formats to 0", () => {
    expect(systemText(apps(), "memory", "pt-BR", pt)).toBe("cerca de 3,0 GB");
    expect(systemText(apps({ systemBucketBytes: 0 }), "memory", "pt-BR", pt)).toBe("não medido agora");
    expect(systemText(apps({ systemBucketBytes: 400_000 }), "memory", "en", en)).toBe(
      "not measured right now",
    );
  });

  it("CPU is hidden only when null", () => {
    expect(systemText(apps({ systemBucketCpuPct: null }), "cpu", "en", en)).toBeNull();
    expect(systemText(apps({ systemBucketCpuPct: 0 }), "cpu", "en", en)).toBe("about 0%");
  });
});

describe("bars (AC-8)", () => {
  it("are relative to the top row", () => {
    const rows = topRows(apps(), "memory");
    expect(barFractions(rows, "memory")).toEqual([1, 7 / 8, 6 / 8, 5 / 8, 4 / 8]);
    expect(barMax(rows, "memory")).toBe(800 * MB);
  });

  it("are all 0, never NaN, when the top value is 0", () => {
    const rows = [row("x", 1, 0), row("y", 1, 0)];
    expect(barFractions(rows, "cpu")).toEqual([0, 0]);
    expect(barMax(rows, "cpu")).toBe(0);
  });
});

describe("process list (AC-8)", () => {
  const procs: ProcessRowDto[] = Array.from({ length: 12 }, (_, i) => ({
    pid: 100 + i,
    name: `p${i}`,
    memoryBytes: (20 - i) * MB,
    cpuPct: i,
  }));

  it("shows ≤ 10 by the dimension with the right remainder", () => {
    const r = row("big", 1, 1, { processCount: 40, processes: procs });
    const mem = processList(r, "memory");
    expect(mem.rows.map((p) => p.pid)).toEqual(procs.slice(0, 10).map((p) => p.pid));
    expect(mem.more).toBe(30);
    const cpu = processList(r, "cpu");
    expect(cpu.rows[0]?.pid).toBe(111);
    expect(cpu.rows).toHaveLength(10);
  });

  it("ties break on the other dimension, then pid", () => {
    const tie = [
      { pid: 3, name: "c", memoryBytes: MB, cpuPct: 1 },
      { pid: 2, name: "b", memoryBytes: MB, cpuPct: 1 },
      { pid: 1, name: "a", memoryBytes: MB, cpuPct: 2 },
    ];
    const r = row("t", 3 * MB, 4, { processCount: 3, processes: tie });
    expect(processList(r, "memory").rows.map((p) => p.pid)).toEqual([1, 2, 3]);
  });

  it("says “e mais 1 processo” at 11", () => {
    const r = row("eleven", 1, 1, { processCount: 11, processes: procs.slice(0, 11) });
    expect(processList(r, "memory").more).toBe(1);
    expect(moreText(1, pt)).toBe("e mais 1 processo");
    expect(moreText(3, pt)).toBe("e mais 3 processos");
    expect(moreText(1, en)).toBe("and 1 more process");
  });
});

describe("texts in both locales (AC-8)", () => {
  it.each([
    ["pt-BR", pt, "6,1 GB", "Alto · 45%", "Médio · 35%", "6,1 gigabytes, 38% da memória", "45% do processador"],
    ["en", en, "6.1 GB", "High · 45%", "Medium · 35%", "6.1 gigabytes, 38% of memory", "45% of the processor"],
  ] as const)("%s", (locale, t, mem, high, medium, meterMem, meterCpu) => {
    expect(valueText(6549825126, "memory", locale, t)).toBe(mem);
    expect(valueText(45, "cpu", locale, t)).toBe(high);
    expect(valueText(35, "cpu", locale, t)).toBe(medium);
    const r = row("chrome", 6549825126, 45);
    expect(meterText(r, "memory", 6549825126 / 0.38, locale, t)).toBe(meterMem);
    expect(meterText(r, "cpu", 16 * GIB, locale, t)).toBe(meterCpu);
  });
});
