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
  /** Engine order, ≤ 3, empty when the verdict is Ok (SPEC-0010 §3.2). */
  reasons: ReasonDto[];
};

export type Severity = "info" | "strained" | "critical";
export type Dimension = "memory" | "storage" | "thermal" | "cpu" | "uptime";
export type ReasonKind =
  | "memoryPressure"
  | "swapGrowth"
  | "swapping"
  | "diskFull"
  | "diskLow"
  | "diskForecast"
  | "hot"
  | "warm"
  | "lowPower"
  | "cpuBusy"
  | "cpuRunaway"
  | "longUptime";
export type CauseId =
  | "spotlight"
  | "photos"
  | "icloud"
  | "timeMachine"
  | "macosUpdate"
  // Windows and Linux only (SPEC-0031 §3.9).
  | "searchIndex"
  | "antivirus"
  | "systemUpdate"
  | "maintenance"
  | "cloudSync"
  | "backup";
export type Certainty = "measured" | "probable";

export type CauseDto = { id: CauseId; certainty: Certainty };

export type CulpritDto = {
  /** `AppUsage.key`; `null` ⇔ the "macOS (sistema)" bucket. */
  key: string | null;
  /** `""` for the bucket (translated through `app.system`). */
  name: string;
  memoryBytes: number;
  cpuPct: number;
  cause: CauseDto | null;
};

export type ReasonDto = {
  kind: ReasonKind;
  severity: Severity;
  dimension: Dimension;
  sinceUnix: number;
  temporary: boolean;
  /** Swap bytes, shown free bytes or whole days. */
  value: number | null;
  byRealFree: boolean;
  /** `cpuRunaway` only. */
  appKey: string | null;
  culprits: CulpritDto[];
};

/** One process of an app row (SPEC-0011 §3.3). */
export type ProcessRowDto = {
  pid: number;
  name: string;
  memoryBytes: number;
  cpuPct: number;
};

/** Rust's quit tracker phase for a row (SPEC-0014 §3.5). */
export type QuitPhase = "quitting" | "stillRunning" | "forcing" | "failed" | "done";

/** `panel_dto/apps.rs`, owned by SPEC-0011 (quit fields: SPEC-0014 §3.2). */
export type AppRowDto = {
  key: string;
  name: string;
  memoryBytes: number;
  cpuPct: number;
  /** A bundle app: `get_app_icons` can render its icon. */
  hasIcon: boolean;
  /** All processes of the app. */
  processCount: number;
  /** ≤ 20: the top 10 by memory ∪ the top 10 by CPU, memory order. */
  processes: ProcessRowDto[];
  /** Not deny-listed and not `done`: the row may show quit controls. */
  canQuit: boolean;
  /** A terminal/IDE child row. */
  ownRow: boolean;
  /** Quitting asks the app itself; else the confirmation lists every process. */
  quitAsksApp: boolean;
  /** What the confirmation must add; never sent on macOS (SPEC-0032 §3.9). */
  quitNote?: "mayLose" | "endsNow";
  /** `null` when no quit is in progress. */
  quit: QuitPhase | null;
  /** App rows: processes the graceful quit also asks to end (≤ 5). */
  quitExtra: ProcessRowDto[];
  quitExtraCount: number;
};

export type TopAppsDto = {
  /** Memory order; the display order comes from `memoryOrder`/`cpuOrder`. */
  rows: AppRowDto[];
  systemBucketBytes: number;
  /** Keys, top 20 by memory. */
  memoryOrder: string[];
  /** Keys, top 20 by CPU. */
  cpuOrder: string[];
  appCount: number;
  totalMemoryBytes: number;
  totalCpuPct: number;
  /** `null` without a CPU reading. */
  systemBucketCpuPct: number | null;
  ramBytes: number;
  /** Keys not in `rows` whose quit is not done; never sent on macOS (SPEC-0032 §3.9). */
  quitRunning?: string[];
};

export type AppsDto =
  | { status: "pending" }
  | { status: "unavailable" }
  | ({ status: "ready" } & TopAppsDto);

/** `report.dims.storage.level` (SPEC-0012). */
export type StorageLevel = "ok" | "low" | "critical";

/** Full Disk Access as the UI shows it (SPEC-0019 §3.6; the debug fake wins). */
export type FdaState = "granted" | "denied" | "unknown";
export type BlockReason = "fullDiskAccess" | "downloadsNotAllowed" | "downloadsDenied" | "system";

/** One SPEC-0018 catalog unit whose root the scanner could not see. */
export type BlockedPlaceDto = {
  /** SPEC-0018 `CategoryId`, camelCase. */
  category: string;
  /** SPEC-0018 `PartId`, camelCase; `null` for single-part categories. */
  part: string | null;
  /** `~/Library/Mail`; the home itself is `~`. */
  displayPath: string;
  reason: BlockReason;
};

/** `StorageDto.access` (SPEC-0019 §3.6): the one FDA/blocked-places contract. */
export type AccessDto = {
  fda: FdaState;
  /** The Full Disk Access pane was opened in this run and FDA is still missing. */
  awaitingGrant: boolean;
  /** A scan finished in this run. */
  scanned: boolean;
  /** ≤ 20, SPEC-0018 catalog order. */
  places: BlockedPlaceDto[];
  /** All blocked places (may exceed `places.length`). */
  blockedCount: number;
  /** Which system tools exist; only Linux sends it (SPEC-0034 §3.8). */
  links?: { systemMonitor: boolean; diskTool: boolean };
};

/** SPEC-0020 §3.2: the category ids, in the list's tie-break order. */
export type CategoryId =
  | "trash"
  | "downloads"
  | "appCaches"
  | "deviceBackups"
  | "docker"
  | "xcode"
  | "nodeModules"
  | "packageCaches"
  | "mailMessages"
  | "localSnapshots"
  // Only Windows and Linux have the last four (SPEC-0034 §3.5).
  | "systemUpdates"
  | "wsl"
  | "sandboxedApps"
  | "systemLogs";

/** One row of "O que mais ocupa espaço" (already filtered and sorted in Rust). */
export type CategoryDto = {
  id: CategoryId;
  /** `null` only for count-only rows (`localSnapshots`). */
  bytes: number | null;
  /** `localSnapshots`: the number of snapshots. */
  count: number | null;
  /** `false`: part of it could not be read ("pelo menos …"). */
  complete: boolean;
  /** Rust may show it in Finder now. */
  revealable: boolean;
};

export type ScanResultDto = {
  finishedAtUnix: number;
  categories: CategoryDto[];
  /** Measured but under 1 MB, not listed. */
  hiddenCount: number;
};

/** `panel_dto/storage_scan.rs` (SPEC-0020). FDA lives in `StorageDto.access`. */
export type StorageScanDto = {
  running: boolean;
  /** End of the last scan, ok or failed (Rust's clock). */
  lastAttemptUnix: number | null;
  /** The last attempt produced no result. */
  failed: boolean;
  /** The last good result, kept while running or after a failure. */
  result: ScanResultDto | null;
};

/** `panel_dto/storage.rs`, owned by SPEC-0012. Bytes are exact JS numbers. */
export type StorageDto = {
  capacity: number;
  /** Finder's number (important usage). */
  available: number;
  realFree: number;
  forecastDays: number | null;
  level: StorageLevel;
  /** Critical because of real free space (`health::by_real_free`). */
  byRealFree: boolean;
  /** SPEC-0019. */
  access: AccessDto;
  /** SPEC-0020. */
  scan: StorageScanDto;
};

/**
 * `panel_dto/usage.rs`: "used / total" in the card headers (SPEC-0025) and the
 * reason line under them (SPEC-0029 §3.4).
 */
export type UsageDto = {
  /** Activity Monitor's "Memory Used" (app + wired + compressed), bytes. */
  memoryUsedBytes: number;
  /** `hw.memsize`, bytes. */
  memoryTotalBytes: number;
  /** The engine's held memory level. */
  memoryLevel: Level;
  /** 0..=100 of the whole Mac. */
  cpuPct: number;
  /** The engine's held CPU level. */
  cpuLevel: Level;
  /** The card's leading reason: not `null` exactly when its level is not "ok". */
  memoryReason: ReasonDto | null;
  /** The problem is over; only the 3-minute hold keeps the level. */
  memoryEasing: boolean;
  cpuReason: ReasonDto | null;
  cpuEasing: boolean;
};

export type PanelSnapshot = {
  /** Strictly increasing; the store keeps only a higher one. */
  seq: number;
  atUnix: number;
  health: HealthReportDto;
  apps: AppsDto;
  /** `null` until the first disk reading. */
  storage: StorageDto | null;
  usage: UsageDto;
};

const LEVELS: readonly string[] = ["ok", "strained", "critical"];
const APP_STATUSES: readonly string[] = ["pending", "unavailable", "ready"];

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/**
 * A light guard for `health:update` payloads: `seq` is a number, the verdict
 * a known level, `health.reasons` an array, `apps.status` a known status and,
 * when ready, `rows` and both orders arrays; `usage` an object with numeric
 * memory and CPU figures (SPEC-0025).
 */
export function isPanelSnapshot(value: unknown): value is PanelSnapshot {
  if (!isObject(value) || typeof value.seq !== "number") return false;
  const { health, apps } = value;
  if (!isObject(health) || typeof health.verdict !== "string" || !LEVELS.includes(health.verdict)) {
    return false;
  }
  if (!Array.isArray(health.reasons)) return false;
  const { usage } = value;
  if (
    !isObject(usage) ||
    typeof usage.memoryUsedBytes !== "number" ||
    typeof usage.memoryTotalBytes !== "number" ||
    typeof usage.cpuPct !== "number"
  ) {
    return false;
  }
  if (!isObject(apps) || typeof apps.status !== "string" || !APP_STATUSES.includes(apps.status)) {
    return false;
  }
  return (
    apps.status !== "ready" ||
    (Array.isArray(apps.rows) && Array.isArray(apps.memoryOrder) && Array.isArray(apps.cpuOrder))
  );
}

/** The latest snapshot, or `null` before the first health report (§3.2). */
export async function getSnapshot(): Promise<PanelSnapshot | null> {
  const value = await invoke<unknown>("get_snapshot");
  if (value === null || value === undefined) return null;
  if (!isPanelSnapshot(value)) throw new Error("get_snapshot returned an invalid snapshot");
  return value;
}

/** The System Settings panes Rust accepts (SPEC-0012 §3.8, SPEC-0019 §3.5). */
export type SettingsPane = "storage" | "fullDiskAccess" | "filesAndFolders";

/** Opens System Settings on `pane`; Rust hides the panel on success. */
export function openSystemSettings(pane: SettingsPane): Promise<void> {
  return invoke<void>("open_system_settings", { pane });
}

/** Opens Activity Monitor; Rust hides the panel on success. */
export function openActivityMonitor(): Promise<void> {
  return invoke<void>("open_activity_monitor");
}

/** `quit_app`'s answer (SPEC-0014 §3.6). */
export type QuitOutcome = "sent" | "gone";
/** `quit_app`'s error, the value the promise rejects with. */
export type QuitError = "denied" | "unknownApp" | "notOwned" | "tooEarly" | "noApp" | "failed";

/**
 * Asks Rust to quit the row `key`; `force` only after "ainda está aberto". `seq` is
 * the snapshot that was on screen; macOS does not send it (SPEC-0032 §3.9).
 */
export function quitApp(key: string, force: boolean, seq?: number): Promise<QuitOutcome> {
  return invoke<QuitOutcome>("quit_app", seq === undefined ? { key, force } : { key, force, seq });
}

/** "Reabrir o Breathbar" (SPEC-0019 §3.5): Full Disk Access applies after a relaunch. */
export function relaunchBreathbar(): Promise<void> {
  return invoke<void>("relaunch_breathbar");
}

/** "Permitir" (SPEC-0019 §3.7): turns the Downloads opt-in on; macOS then asks. */
export function allowDownloads(): Promise<void> {
  return invoke<void>("allow_downloads");
}

/** `reveal_in_finder`'s error (SPEC-0020 §3.4), the value the promise rejects with. */
export type RevealError = "notScanned" | "gone" | "notOpened" | "mainThreadUnavailable";

/** "Mostrar no Finder": Rust reveals only the folders its last scan measured. */
export function revealInFinder(category: CategoryId): Promise<void> {
  return invoke<void>("reveal_in_finder", { category });
}

/** SPEC-0018's `RescanOutcome`. */
export type RescanOutcome = "started" | "alreadyRunning" | "tooSoon";

/** `rescan_storage`'s answer: Rust's clock right before the request. */
export type RescanAck = { startedAtUnix: number; outcome: RescanOutcome };

/** "Verificar de novo" (SPEC-0020 §3.5); never rejects in Rust. */
export function rescanStorage(): Promise<RescanAck> {
  return invoke<RescanAck>("rescan_storage");
}
