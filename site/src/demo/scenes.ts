import type {
  AppRowDto,
  CategoryDto,
  CategoryId,
  Level,
  PanelSnapshot,
  ProcessRowDto,
  ReasonDto,
  StorageLevel,
} from "@/lib/ipc";

/**
 * The demo's made-up Macs (SPEC-0028 §3.3), one per level. Same shape as
 * Rust's snapshot, so the site renders the app's real panel. The numbers add
 * up: listed apps + others + macOS = memory used, and the levels follow
 * `docs/product/health-model.md` (scenes.test.ts).
 */
export const SCENES = ["ok", "strained", "critical"] as const;
export type SceneName = (typeof SCENES)[number];

export function isSceneName(value: unknown): value is SceneName {
  return (SCENES as readonly unknown[]).includes(value);
}

export const GIB = 1024 ** 3;
export const GB = 1e9;
export const RAM_GIB = 16;
export const DISK_GB = 494;

/** key, name, memory (GiB), CPU (% of the Mac), processes. */
type AppSpec = readonly [key: string, name: string, gib: number, cpu: number, processes: number];
type CategorySpec = readonly [id: CategoryId, gb: number];

type Scene = {
  verdict: Level;
  memoryLevel: Level;
  cpuLevel: Level;
  storageLevel: StorageLevel;
  apps: readonly AppSpec[];
  /** Apps that are open but not listed. */
  others: { count: number; gib: number; cpu: number };
  system: { gib: number; cpu: number };
  freeGb: number;
  forecastDays: number | null;
  categories: readonly CategorySpec[];
};

const CATEGORIES: readonly CategorySpec[] = [
  ["downloads", 42.5],
  ["appCaches", 18.2],
  ["deviceBackups", 14.6],
  ["trash", 6.4],
  ["mailMessages", 3.1],
];

const DATA: Record<SceneName, Scene> = {
  ok: {
    verdict: "ok",
    memoryLevel: "ok",
    cpuLevel: "ok",
    storageLevel: "ok",
    apps: [
      ["chrome", "Google Chrome", 2.1, 3, 14],
      ["figma", "Figma", 1.1, 2, 5],
      ["slack", "Slack", 0.9, 1, 6],
      ["spotify", "Spotify", 0.5, 1, 4],
      ["mail", "Mail", 0.4, 0, 2],
    ],
    others: { count: 6, gib: 1.2, cpu: 1 },
    system: { gib: 2.4, cpu: 3 },
    freeGb: 210,
    forecastDays: null,
    categories: CATEGORIES,
  },
  strained: {
    verdict: "strained",
    memoryLevel: "strained",
    cpuLevel: "ok",
    storageLevel: "ok",
    apps: [
      ["chrome", "Google Chrome", 6.1, 19, 38],
      ["slack", "Slack", 1.7, 4, 7],
      ["figma", "Figma", 1.4, 6, 5],
      ["spotify", "Spotify", 0.7, 1, 4],
      ["mail", "Mail", 0.5, 0, 2],
    ],
    others: { count: 9, gib: 1.8, cpu: 3 },
    system: { gib: 2.6, cpu: 5 },
    freeGb: 38,
    forecastDays: 12,
    categories: [
      ["downloads", 96.3],
      ["deviceBackups", 61.8],
      ["appCaches", 37.4],
      ["trash", 21.6],
      ["mailMessages", 8.2],
    ],
  },
  critical: {
    verdict: "critical",
    memoryLevel: "ok",
    cpuLevel: "ok",
    storageLevel: "critical",
    apps: [
      ["chrome", "Google Chrome", 2.4, 5, 16],
      ["slack", "Slack", 1.2, 2, 6],
      ["figma", "Figma", 1.1, 3, 5],
      ["spotify", "Spotify", 0.6, 1, 4],
      ["mail", "Mail", 0.4, 0, 2],
    ],
    others: { count: 7, gib: 1.4, cpu: 2 },
    system: { gib: 2.5, cpu: 4 },
    freeGb: 6.2,
    forecastDays: null,
    categories: [
      ["downloads", 118.7],
      ["deviceBackups", 74.1],
      ["appCaches", 46.9],
      ["trash", 33.5],
      ["mailMessages", 9.8],
    ],
  },
};

/** The app to blame in a scene: the tooltip names it, and quitting it helps. */
export const CULPRIT: Record<SceneName, string | null> = { ok: null, strained: "chrome", critical: null };

function processes(name: string, count: number, bytes: number, cpu: number, firstPid: number): ProcessRowDto[] {
  // The main process first, then its helpers, each smaller than the last.
  const listed = Math.min(count, 10);
  const weights = Array.from({ length: listed }, (_, i) => 1 / (i + 1));
  const sum = weights.reduce((a, b) => a + b, 0);
  return weights.map((w, i) => ({
    pid: firstPid + i * 7,
    name: i === 0 ? name : `${name} Helper`,
    memoryBytes: Math.round((bytes * w) / sum),
    cpuPct: (cpu * w) / sum,
  }));
}

function row([key, name, gib, cpu, count]: AppSpec, index: number): AppRowDto {
  const memoryBytes = Math.round(gib * GIB);
  return {
    key,
    name,
    memoryBytes,
    cpuPct: cpu,
    hasIcon: true,
    processCount: count,
    processes: processes(name, count, memoryBytes, cpu, 500 + index * 90),
    canQuit: true,
    ownRow: false,
    quitAsksApp: true,
    quit: null,
    quitExtra: [],
    quitExtraCount: 0,
  };
}

function category([id, gb]: CategorySpec): CategoryDto {
  return { id, bytes: Math.round(gb * GB), count: null, complete: true, revealable: true };
}

/** What VoiceOver reads after the level (SPEC-0010 §3.5), as the engine sends it. */
function reasons(s: Scene, rows: AppRowDto[], sinceUnix: number): ReasonDto[] {
  const base = { sinceUnix, temporary: false, byRealFree: false, appKey: null };
  if (s.storageLevel === "critical") {
    const value = Math.round(s.freeGb * GB);
    return [{ ...base, kind: "diskFull", severity: "critical", dimension: "storage", value, culprits: [] }];
  }
  if (s.memoryLevel === "ok") return [];
  const culprits = rows
    .slice(0, 1)
    .map(({ key, name, memoryBytes, cpuPct }) => ({ key, name, memoryBytes, cpuPct, cause: null }));
  return [{ ...base, kind: "memoryPressure", severity: "strained", dimension: "memory", value: 0, culprits }];
}

/** A full snapshot of a scene. `seq` must grow with every one the panel gets. */
export function sceneSnapshot(name: SceneName, seq: number, nowUnix: number): PanelSnapshot {
  const s = DATA[name];
  const rows = s.apps.map(row);
  const sum = (pick: (a: AppSpec) => number) => s.apps.reduce((total, a) => total + pick(a), 0);
  const memory = sum((a) => a[2]) + s.others.gib;
  const cpu = sum((a) => a[3]) + s.others.cpu;
  const byCpu = [...rows].sort((a, b) => b.cpuPct - a.cpuPct || b.memoryBytes - a.memoryBytes);
  const checked = nowUnix - 3 * 3600;
  const why = reasons(s, rows, nowUnix - 240);
  return {
    seq,
    atUnix: nowUnix,
    health: { verdict: s.verdict, sinceUnix: nowUnix - 240, reasons: why },
    apps: {
      status: "ready",
      rows,
      systemBucketBytes: Math.round(s.system.gib * GIB),
      memoryOrder: rows.map((r) => r.key),
      cpuOrder: byCpu.map((r) => r.key),
      appCount: rows.length + s.others.count,
      totalMemoryBytes: Math.round(memory * GIB),
      totalCpuPct: cpu,
      systemBucketCpuPct: s.system.cpu,
      ramBytes: RAM_GIB * GIB,
    },
    storage: {
      capacity: DISK_GB * GB,
      available: Math.round(s.freeGb * GB),
      realFree: Math.round(s.freeGb * GB),
      forecastDays: s.forecastDays,
      level: s.storageLevel,
      byRealFree: false,
      access: { fda: "granted", awaitingGrant: false, scanned: true, places: [], blockedCount: 0 },
      scan: {
        running: false,
        lastAttemptUnix: checked,
        failed: false,
        result: { finishedAtUnix: checked, categories: s.categories.map(category), hiddenCount: 0 },
      },
    },
    usage: {
      memoryUsedBytes: Math.round((memory + s.system.gib) * GIB),
      memoryTotalBytes: RAM_GIB * GIB,
      memoryLevel: s.memoryLevel,
      cpuPct: cpu + s.system.cpu,
      cpuLevel: s.cpuLevel,
      memoryReason: why.find((r) => r.dimension === "memory") ?? null,
      memoryEasing: false,
      cpuReason: null,
      cpuEasing: false,
    },
  };
}

/** The same snapshot while `key` is being asked to quit (the row's status line). */
export function quitting(snapshot: PanelSnapshot, key: string, seq: number): PanelSnapshot {
  if (snapshot.apps.status !== "ready") return snapshot;
  const rows = snapshot.apps.rows.map((r) => (r.key === key ? { ...r, quit: "quitting" as const } : r));
  return { ...snapshot, seq, apps: { ...snapshot.apps, rows } };
}

/**
 * The snapshot after `key` closed: its row is gone and its memory and CPU are
 * free. Memory back under 80% reads "All good" (the demo's shortcut: the app
 * itself waits 3 minutes before it calls a level clear).
 */
export function withoutApp(snapshot: PanelSnapshot, key: string, seq: number): PanelSnapshot {
  const { apps, usage } = snapshot;
  if (apps.status !== "ready") return snapshot;
  const gone = apps.rows.find((r) => r.key === key);
  if (!gone) return { ...snapshot, seq };
  const memoryUsedBytes = usage.memoryUsedBytes - gone.memoryBytes;
  const memoryLevel: Level = memoryUsedBytes < 0.8 * usage.memoryTotalBytes ? "ok" : usage.memoryLevel;
  const memoryReason = memoryLevel === "ok" ? null : usage.memoryReason;
  const keep = (k: string) => k !== key;
  const storage = snapshot.storage?.level;
  const verdict: Level = storage === "critical" ? "critical" : memoryLevel;
  return {
    ...snapshot,
    seq,
    health: {
      verdict,
      sinceUnix: snapshot.atUnix,
      reasons: verdict === "ok" ? [] : snapshot.health.reasons,
    },
    apps: {
      ...apps,
      rows: apps.rows.filter((r) => keep(r.key)),
      memoryOrder: apps.memoryOrder.filter(keep),
      cpuOrder: apps.cpuOrder.filter(keep),
      appCount: apps.appCount - 1,
      totalMemoryBytes: apps.totalMemoryBytes - gone.memoryBytes,
      totalCpuPct: apps.totalCpuPct - gone.cpuPct,
    },
    usage: { ...usage, memoryUsedBytes, memoryLevel, memoryReason, cpuPct: usage.cpuPct - gone.cpuPct },
  };
}
