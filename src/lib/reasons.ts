import { elapsed, formatDuration } from "@/lib/duration";
import { formatDisk, formatMemory } from "@/lib/format";
import type { Locale, Translate } from "@/lib/i18n";
import type { AppsDto, CulpritDto, HealthReportDto, ReasonDto, ReasonKind } from "@/lib/ipc";

/**
 * The verdict card's and the Why list's sentences (SPEC-0010 §3.5). Pure:
 * components only render what these return. Bytes come from `format.ts`.
 */

/** Every catalog key this spec reads (checked in both catalogs, AC-9). */
export const VERDICT_KEYS: readonly string[] = [
  "verdict.since",
  "verdict.announce",
  "verdict.sentence.ok",
  "verdict.sentence.memory",
  "verdict.sentence.swap",
  "verdict.sentence.cpuBusy",
  "verdict.sentence.runaway",
  "verdict.sentence.hot",
  "verdict.sentence.hotCritical",
  "verdict.sentence.diskLow",
  "verdict.sentence.diskFull",
  "verdict.sentence.diskFullRealFree",
  "verdict.action.storage",
  "why.title",
  "why.nothing",
  "why.temporary",
  "why.severity.critical",
  "why.severity.strained",
  "why.severity.info",
  "reason.approx",
  "reason.probable",
  "reason.memory.low",
  "reason.memory.lowOne",
  "reason.memory.lowTwo",
  "reason.cpu.busy",
  "reason.cpu.busyTop",
  "reason.cpu.runaway",
  "reason.thermal.hot",
  "reason.thermal.hotCritical",
  "reason.thermal.warm",
  "reason.thermal.lowPower",
  "reason.storage.low",
  "reason.storage.full",
  "reason.storage.fullRealFree",
  "reason.storage.forecast",
  "reason.storage.forecastOne",
  "reason.uptime.long",
  "time.lessThanMinute",
  "time.minutes",
  "time.hours",
  "time.dayOne",
  "time.days",
  "tray.level.ok",
  "tray.level.strained",
  "tray.level.critical",
  "tray.reason.diskLow",
  "tray.reason.diskFull",
  "cause.spotlight",
  "cause.photos",
  "cause.icloud",
  "cause.timeMachine",
  "cause.macosUpdate",
  "app.system",
  "storage.openFailed",
];

/** The tray's rule (`tray::view::fit_name`): 32 code points plus "…". */
const NAME_MAX = 32;

function cutName(name: string): string {
  const points = [...name];
  return points.length <= NAME_MAX ? name : `${points.slice(0, NAME_MAX).join("")}…`;
}

/** A culprit's friendly name: its cause, "macOS (sistema)" or the app name. */
export function displayName(c: CulpritDto, t: Translate): string {
  if (c.cause) {
    const label = t(`cause.${c.cause.id}`);
    return c.cause.certainty === "probable" ? t("reason.probable", { label }) : label;
  }
  if (c.key === null) return t("app.system");
  return cutName(c.name);
}

/** Memory size; the System bucket is an estimate (`reason.approx`). */
export function culpritSize(c: CulpritDto, locale: Locale, t: Translate): string {
  const size = formatMemory(c.memoryBytes, locale);
  return c.key === null ? t("reason.approx", { size }) : size;
}

const loggedMissing = new Set<ReasonKind>();

/** The engine always sends a value where one is needed; log a gap once per kind. */
function missingValue(kind: ReasonKind) {
  if (loggedMissing.has(kind)) return;
  loggedMissing.add(kind);
  console.error(`reasons: ${kind} has no value`);
}

function isMemory(kind: ReasonKind): boolean {
  return kind === "memoryPressure" || kind === "swapGrowth" || kind === "swapping";
}

function memoryText(r: ReasonDto, t: Translate, locale: Locale): string {
  const [first, second] = r.culprits;
  if (!first) return t("reason.memory.low");
  const app = displayName(first, t);
  const size = culpritSize(first, locale, t);
  if (!second) return t("reason.memory.lowOne", { app, size });
  return t("reason.memory.lowTwo", {
    app,
    size,
    app2: displayName(second, t),
    size2: culpritSize(second, locale, t),
  });
}

function runawayApp(r: ReasonDto, t: Translate): string {
  const first = r.culprits[0];
  return first ? displayName(first, t) : cutName(r.appKey ?? "");
}

/**
 * One Why-list sentence, no final period. `null` only for a kind this build
 * does not know (logged; the reason is skipped).
 */
export function reasonText(
  r: ReasonDto,
  t: Translate,
  locale: Locale,
  nowUnix: number,
): string | null {
  const duration = () => formatDuration(elapsed(r.sinceUnix, nowUnix), t);
  const kind = r.kind;
  switch (kind) {
    case "memoryPressure":
    case "swapGrowth":
    case "swapping":
      return memoryText(r, t, locale);
    case "cpuBusy": {
      const first = r.culprits[0];
      return first
        ? t("reason.cpu.busyTop", { duration: duration(), app: displayName(first, t) })
        : t("reason.cpu.busy", { duration: duration() });
    }
    case "cpuRunaway":
      return t("reason.cpu.runaway", { app: runawayApp(r, t), duration: duration() });
    case "hot":
      return t(r.severity === "critical" ? "reason.thermal.hotCritical" : "reason.thermal.hot");
    case "warm":
      return t("reason.thermal.warm");
    case "lowPower":
      return t("reason.thermal.lowPower");
    case "diskLow":
    case "diskFull": {
      if (r.value === null) {
        missingValue(kind);
        return t(kind === "diskLow" ? "tray.reason.diskLow" : "tray.reason.diskFull");
      }
      const free = formatDisk(r.value, locale);
      if (kind === "diskLow") return t("reason.storage.low", { free });
      return t(r.byRealFree ? "reason.storage.fullRealFree" : "reason.storage.full", { free });
    }
    case "diskForecast":
      if (r.value === null) {
        missingValue(kind);
        return t("tray.reason.diskLow");
      }
      return r.value === 1
        ? t("reason.storage.forecastOne")
        : t("reason.storage.forecast", { days: r.value });
    case "longUptime":
      if (r.value === null) {
        missingValue(kind);
        return null;
      }
      return t("reason.uptime.long", { days: r.value });
    default: {
      const unknown: never = kind;
      console.error(`reasons: unknown kind "${String(unknown)}" skipped`);
      return null;
    }
  }
}

/** The card's sentence, from the top reason (timeless; §3.5). */
export function verdictSentence(report: HealthReportDto, t: Translate, locale: Locale): string {
  const r = report.reasons[0];
  if (!r) return t("verdict.sentence.ok");
  if (isMemory(r.kind)) {
    const swapping = r.kind !== "memoryPressure" || (r.value ?? 0) > 0;
    return t(swapping ? "verdict.sentence.swap" : "verdict.sentence.memory");
  }
  switch (r.kind) {
    case "cpuBusy":
      return t("verdict.sentence.cpuBusy");
    case "cpuRunaway":
      return t("verdict.sentence.runaway", { app: runawayApp(r, t) });
    case "hot":
      return t(r.severity === "critical" ? "verdict.sentence.hotCritical" : "verdict.sentence.hot");
    case "diskLow":
    case "diskFull": {
      if (r.value === null) {
        missingValue(r.kind);
        return `${t(r.kind === "diskLow" ? "tray.reason.diskLow" : "tray.reason.diskFull")}.`;
      }
      const free = formatDisk(r.value, locale);
      if (r.kind === "diskLow") return t("verdict.sentence.diskLow", { free });
      return t(r.byRealFree ? "verdict.sentence.diskFullRealFree" : "verdict.sentence.diskFull", {
        free,
      });
    }
    default:
      // Info kinds are never first (SPEC-0007 §3.8): fall back to the list text.
      return reasonText(r, t, locale, r.sinceUnix) ?? t("verdict.sentence.ok");
  }
}

export type Suggestion = { kind: "storage" } | { kind: "quit"; key: string; name: string };

/**
 * The card's one action (SPEC-0010 §3.6 slot): storage when the top reason is
 * the disk; "Sair do {app}" (SPEC-0014 §3.1 item 8) when it is memory or CPU
 * and its culprit is a quittable row with no known system cause.
 */
export function suggestionFor(report: HealthReportDto, apps?: AppsDto): Suggestion | null {
  const top = report.reasons[0];
  if (top === undefined) return null;
  if (top.kind === "diskLow" || top.kind === "diskFull") return { kind: "storage" };
  if (top.dimension !== "memory" && top.dimension !== "cpu") return null;
  const key = top.appKey ?? top.culprits[0]?.key ?? null;
  if (key === null || apps?.status !== "ready") return null;
  const culprit = top.culprits.find((c) => c.key === key);
  if (culprit?.cause) return null;
  const row = apps.rows.find((r) => r.key === key);
  return row?.canQuit ? { kind: "quit", key, name: row.name } : null;
}
