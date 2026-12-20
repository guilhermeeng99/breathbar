import { formatMemory, formatPercent, spokenSize } from "@/lib/format";
import type { Locale, Translate } from "@/lib/i18n";
import type { AppRowDto, HealthReportDto, ProcessRowDto, TopAppsDto } from "@/lib/ipc";

/**
 * Pure logic of the "Quem mais usa" section (SPEC-0011 §3.1, §3.5). Text
 * comes from SPEC-0009's `format.ts`; nothing here formats bytes itself.
 */

export type Dimension = "memory" | "cpu";
export type CpuLevel = "low" | "medium" | "high";

/** App rows shown per dimension. */
export const VISIBLE_ROWS = 5;
/** Processes listed in an expanded row. */
export const VISIBLE_PROCESSES = 10;

/**
 * The top reason's dimension (`reasons` arrives with SPEC-0010; read
 * defensively so this compiles with or without it).
 */
function topReasonDimension(health: HealthReportDto): unknown {
  const reasons = (health as { reasons?: ReadonlyArray<{ dimension?: unknown }> }).reasons;
  return Array.isArray(reasons) ? reasons[0]?.dimension : undefined;
}

/** Rule 1: `cpu` when the top reason is about the processor, else `memory`. */
export function defaultDimension(health: HealthReportDto): Dimension {
  return topReasonDimension(health) === "cpu" ? "cpu" : "memory";
}

/** Rule 5, on the rounded % so word and number agree: < 10, < 40, ≥ 40. */
export function cpuLevel(pct: number): CpuLevel {
  const rounded = Number.isNaN(pct) ? 0 : Math.round(Math.min(100, Math.max(0, pct)));
  if (rounded < 10) return "low";
  if (rounded < 40) return "medium";
  return "high";
}

export function valueOf(row: AppRowDto | ProcessRowDto, dim: Dimension): number {
  return dim === "memory" ? row.memoryBytes : row.cpuPct;
}

/** The first five of the dimension's order, as rows. */
export function topRows(apps: TopAppsDto, dim: Dimension): AppRowDto[] {
  const byKey = new Map(apps.rows.map((r) => [r.key, r]));
  const order = dim === "memory" ? apps.memoryOrder : apps.cpuOrder;
  return order
    .slice(0, VISIBLE_ROWS)
    .map((key) => byKey.get(key))
    .filter((r): r is AppRowDto => r !== undefined);
}

/**
 * Rule 8: while frozen, the frozen rows keep their order, with fresh data
 * when the snapshot still has them and their last data otherwise.
 */
export function visibleRows(
  apps: TopAppsDto,
  dim: Dimension,
  frozen: readonly AppRowDto[] | null,
): AppRowDto[] {
  if (frozen === null || frozen.length === 0) return topRows(apps, dim);
  const byKey = new Map(apps.rows.map((r) => [r.key, r]));
  return frozen.map((r) => byKey.get(r.key) ?? r);
}

export type Others = { value: number; count: number };

/** Rule 6: everything not shown; `null` (hidden) when `appCount ≤ 5`. */
export function others(
  apps: TopAppsDto,
  dim: Dimension,
  shown: readonly AppRowDto[] = topRows(apps, dim),
): Others | null {
  if (apps.appCount <= VISIBLE_ROWS) return null;
  const present = new Set(apps.rows.map((r) => r.key));
  const live = shown.filter((r) => present.has(r.key));
  const total = dim === "memory" ? apps.totalMemoryBytes : apps.totalCpuPct;
  const sum = live.reduce((acc, r) => acc + valueOf(r, dim), 0);
  return { value: Math.max(0, total - sum), count: Math.max(0, apps.appCount - live.length) };
}

/** Rule 4: value ÷ the largest shown value; all 0 (no NaN) when that is 0. */
export function barFractions(rows: readonly AppRowDto[], dim: Dimension): number[] {
  const max = barMax(rows, dim);
  return rows.map((r) => (max > 0 ? Math.max(0, valueOf(r, dim)) / max : 0));
}

/** The meter's `max`: the largest shown value (0 when none; `Meter` then uses 1). */
export function barMax(rows: readonly AppRowDto[], dim: Dimension): number {
  const max = Math.max(0, ...rows.map((r) => valueOf(r, dim)));
  return max > 0 ? max : 0;
}

export type ProcessList = { rows: ProcessRowDto[]; more: number };

/** Rule 9: ≤ 10 processes by the dimension (ties: other dimension, pid). */
export function processList(row: AppRowDto, dim: Dimension): ProcessList {
  const other: Dimension = dim === "memory" ? "cpu" : "memory";
  const sorted = [...row.processes].sort(
    (a, b) => valueOf(b, dim) - valueOf(a, dim) || valueOf(b, other) - valueOf(a, other) || a.pid - b.pid,
  );
  const rows = sorted.slice(0, VISIBLE_PROCESSES);
  return { rows, more: Math.max(0, row.processCount - rows.length) };
}

/** An app or process row's value: "6,1 GB" or "Alto · 45%". */
export function valueText(value: number, dim: Dimension, locale: Locale, t: Translate): string {
  if (dim === "memory") return formatMemory(value, locale);
  return t("apps.value.cpu", { level: t(`apps.cpu.${cpuLevel(value)}`), pct: formatPercent(value) });
}

/** "Outros apps": the value without a level word. */
export function othersText(value: number, dim: Dimension, locale: Locale): string {
  return dim === "memory" ? formatMemory(value, locale) : formatPercent(value);
}

/**
 * Rule 7: "cerca de 3,4 GB" / "cerca de 5%"; memory that formats to 0 reads
 * `apps.system.unmeasured`. `null` = the row is hidden (CPU without a value).
 */
export function systemText(apps: TopAppsDto, dim: Dimension, locale: Locale, t: Translate): string | null {
  if (dim === "cpu") {
    if (apps.systemBucketCpuPct === null) return null;
    return t("apps.value.about", { value: formatPercent(apps.systemBucketCpuPct) });
  }
  const text = formatMemory(apps.systemBucketBytes, locale);
  return text === formatMemory(0, locale)
    ? t("apps.system.unmeasured")
    : t("apps.value.about", { value: text });
}

/** The meter's spoken value: the absolute share of the whole Mac (§3.6). */
export function meterText(
  row: AppRowDto,
  dim: Dimension,
  ramBytes: number,
  locale: Locale,
  t: Translate,
): string {
  if (dim === "cpu") return t("apps.meter.cpu", { pct: formatPercent(row.cpuPct) });
  const share = ramBytes > 0 ? (row.memoryBytes / ramBytes) * 100 : 0;
  return t("apps.meter.memory", {
    size: spokenSize(formatMemory(row.memoryBytes, locale), t),
    pct: formatPercent(share),
  });
}

/** "23 outros apps" / "1 outro app". */
export function othersCountText(count: number, t: Translate): string {
  return count === 1 ? t("apps.othersCount.one") : t("apps.othersCount.other", { count });
}

/** "e mais 3 processos" / "e mais 1 processo". */
export function moreText(count: number, t: Translate): string {
  return count === 1 ? t("apps.processes.more.one") : t("apps.processes.more.other", { count });
}

/** Keys whose icons the section wants: first five of both orders, bundles only. */
export function iconKeys(apps: TopAppsDto): string[] {
  const byKey = new Map(apps.rows.map((r) => [r.key, r]));
  const keys = [...apps.memoryOrder.slice(0, VISIBLE_ROWS), ...apps.cpuOrder.slice(0, VISIBLE_ROWS)];
  return [...new Set(keys)].filter((k) => byKey.get(k)?.hasIcon === true);
}
