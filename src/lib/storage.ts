import { formatDisk, spokenSize } from "@/lib/format";
import type { Locale, Translate } from "@/lib/i18n";
import type { Level, StorageDto, StorageLevel } from "@/lib/ipc";

export type Headline = { kind: "available" | "realFree"; bytes: number };

/**
 * SPEC-0006's "shown free": the real free number only when storage is
 * Critical because of it and it is below Finder's number.
 */
export function storageHeadline(s: StorageDto): Headline {
  if (s.byRealFree && s.realFree < s.available) return { kind: "realFree", bytes: s.realFree };
  return { kind: "available", bytes: s.available };
}

/**
 * Used bytes as the header shows them (SPEC-0025 §3.2): the capacity minus
 * the shown free number, clamped to 0..capacity. The Storage list's
 * "Outros" row is this minus the listed categories.
 */
export function storageUsedBytes(s: StorageDto): number {
  const cap = Math.max(0, s.capacity);
  return Math.min(cap, Math.max(0, cap - storageHeadline(s).bytes));
}

/**
 * The card header's "used / total" (SPEC-0025 §3.2): used is the capacity
 * minus the shown free number (Finder's, or the real one when that is what
 * keeps the disk Critical, so the number agrees with the red), formatted like
 * Finder; Low is coloured as strained. `label` is the spoken sentence, units
 * written out, ending with the level in words, so the level is never colour
 * alone (NFR-5, UX §8).
 */
export function storageFigure(
  s: StorageDto,
  locale: Locale,
  t: Translate,
): { used: string; total: string; level: Level; label: string } {
  const cap = Math.max(0, s.capacity);
  const used = formatDisk(storageUsedBytes(s), locale);
  const total = formatDisk(cap, locale);
  const level: Level = s.level === "ok" ? "ok" : s.level === "low" ? "strained" : "critical";
  const label = t("storage.figureLabel", {
    used: spokenSize(used, t),
    total: spokenSize(total, t),
    level: t(levelWordsKey(s.level) ?? "tray.level.ok"),
  });
  return { used, total, level, label };
}

/** The level's words (the tray's), or null for Ok. */
export function levelWordsKey(level: StorageLevel): string | null {
  if (level === "low") return "tray.reason.diskLow";
  if (level === "critical") return "tray.reason.diskFull";
  return null;
}
