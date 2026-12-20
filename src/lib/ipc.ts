import { invoke } from "@tauri-apps/api/core";

/**
 * Mirror of Rust's `panel_dto` (SPEC-0009 §3.1). Each section spec adds its
 * own fields to its sub-DTO; the envelope's five fields are fixed.
 */
export type Level = "ok" | "strained" | "critical";

/** `panel_dto/health.rs`, owned by SPEC-0010. */
export type HealthReportDto = {
  verdict: Level;
  /** Unix seconds of the last verdict change. */
  sinceUnix: number;
};

/** `panel_dto/apps.rs`, owned by SPEC-0011. */
export type AppRowDto = {
  key: string;
  name: string;
  memoryBytes: number;
  cpuPct: number;
};

export type TopAppsDto = {
  /** Memory order; display order comes from SPEC-0011's order arrays. */
  rows: AppRowDto[];
  systemBucketBytes: number;
};

export type AppsDto = { status: "pending" } | ({ status: "ready" } & TopAppsDto);

/** `panel_dto/storage.rs`, owned by SPEC-0012. */
export type StorageDto = {
  capacity: number;
  available: number;
  realFree: number;
  forecastDays: number | null;
};

export type PanelSnapshot = {
  /** Strictly increasing; the store keeps only a higher one. */
  seq: number;
  atUnix: number;
  health: HealthReportDto;
  apps: AppsDto;
  /** `null` until the first disk reading. */
  storage: StorageDto | null;
};

const LEVELS: readonly string[] = ["ok", "strained", "critical"];
/** SPEC-0011 adds "unavailable". */
const APP_STATUSES: readonly string[] = ["pending", "ready"];

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/**
 * A light guard for `health:update` payloads: `seq` is a number, the verdict
 * a known level, `apps.status` a known status and, when ready, `rows` an array.
 */
export function isPanelSnapshot(value: unknown): value is PanelSnapshot {
  if (!isObject(value) || typeof value.seq !== "number") return false;
  const { health, apps } = value;
  if (!isObject(health) || typeof health.verdict !== "string" || !LEVELS.includes(health.verdict)) {
    return false;
  }
  if (!isObject(apps) || typeof apps.status !== "string" || !APP_STATUSES.includes(apps.status)) {
    return false;
  }
  return apps.status !== "ready" || Array.isArray(apps.rows);
}

/** The latest snapshot, or `null` before the first health report (§3.2). */
export async function getSnapshot(): Promise<PanelSnapshot | null> {
  const value = await invoke<unknown>("get_snapshot");
  if (value === null || value === undefined) return null;
  if (!isPanelSnapshot(value)) throw new Error("get_snapshot returned an invalid snapshot");
  return value;
}
