import type { AppRowDto, TopAppsDto } from "@/lib/ipc";

/** Synthetic top-apps data for SPEC-0011's tests. */
export const MB = 1 << 20;
export const GIB = 1 << 30;

export function row(key: string, memoryBytes: number, cpuPct: number, extra: Partial<AppRowDto> = {}): AppRowDto {
  return {
    key,
    name: key,
    memoryBytes,
    cpuPct,
    hasIcon: true,
    processCount: 1,
    processes: [{ pid: 1, name: key, memoryBytes, cpuPct }],
    canQuit: false,
    ownRow: false,
    quitAsksApp: true,
    quit: null,
    quitExtra: [],
    quitExtraCount: 0,
    ...extra,
  };
}

/** Apps a…h: memory falls, CPU rises with the letter. */
export function apps(overrides: Partial<TopAppsDto> = {}): TopAppsDto {
  const rows = "abcdefgh".split("").map((k, i) => row(k, (8 - i) * 100 * MB, i * 5));
  return {
    rows,
    systemBucketBytes: 3 * GIB,
    memoryOrder: rows.map((r) => r.key),
    cpuOrder: [...rows].reverse().map((r) => r.key),
    appCount: 20,
    totalMemoryBytes: 5000 * MB,
    totalCpuPct: 150,
    systemBucketCpuPct: 5,
    ramBytes: 16 * GIB,
    ...overrides,
  };
}
