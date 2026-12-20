import { formatDisk, formatPercent, spokenSize } from "@/lib/format";
import type { Locale, Translate } from "@/lib/i18n";
import type { StorageDto, StorageLevel } from "@/lib/ipc";

/** Bytes per bar segment; the three sum to the capacity (SPEC-0012 §3.3). */
export type Segments = { used: number; purgeable: number; free: number };

/**
 * Used / space macOS frees on its own (an estimate: Finder's number minus what
 * is free right now) / free. Clamped first, so odd inputs never break the bar.
 */
export function storageSegments(s: StorageDto): Segments {
  const cap = Math.max(0, s.capacity);
  if (cap === 0) return { used: 0, purgeable: 0, free: 0 };
  const avail = Math.min(Math.max(0, s.available), cap);
  const real = Math.min(Math.max(0, s.realFree), avail);
  return { used: cap - avail, purgeable: avail - real, free: real };
}

export type Headline = { kind: "available" | "realFree"; bytes: number };

/**
 * SPEC-0006's "shown free": the real free number only when storage is
 * Critical because of it and it is below Finder's number.
 */
export function storageHeadline(s: StorageDto): Headline {
  if (s.byRealFree && s.realFree < s.available) return { kind: "realFree", bytes: s.realFree };
  return { kind: "available", bytes: s.available };
}

/** The level's words (the tray's), or null for Ok. */
export function levelWordsKey(level: StorageLevel): string | null {
  if (level === "low") return "tray.reason.diskLow";
  if (level === "critical") return "tray.reason.diskFull";
  return null;
}

/** Rounded used percent of the capacity (0 when the capacity is 0). */
export function usedPercent(s: StorageDto): number {
  const { used } = storageSegments(s);
  return s.capacity > 0 ? Math.round((used / s.capacity) * 100) : 0;
}

/** The meter's spoken value text: units written out, then the level words. */
export function meterText(s: StorageDto, locale: Locale, t: Translate): string {
  const seg = storageSegments(s);
  const spoken = (bytes: number) => spokenSize(formatDisk(bytes, locale), t);
  const pct = s.capacity > 0 ? (seg.used / s.capacity) * 100 : 0;
  const text = t("storage.meterText", {
    used: spoken(seg.used),
    percent: formatPercent(pct),
    purgeable: spoken(seg.purgeable),
    free: spoken(seg.free),
    capacity: spoken(s.capacity),
  });
  const words = levelWordsKey(s.level);
  return words ? `${text}. ${t(words)}` : text;
}
