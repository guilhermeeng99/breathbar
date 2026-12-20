import type { Translate } from "@/lib/i18n";

/**
 * Durations for the panel (SPEC-0010 §3.5, D2): catalog keys, not
 * `Intl.RelativeTimeFormat`, so the text is the UX spec's exactly in Vitest
 * and in WebKit.
 */

/** Seconds from `fromUnix` to `nowUnix` (the snapshot's `atUnix`), never negative. */
export function elapsed(fromUnix: number, nowUnix: number): number {
  return Math.max(0, nowUnix - fromUnix);
}

/** "menos de 1 min", "4 min", "3 h", "1 dia", "16 dias". */
export function formatDuration(seconds: number, t: Translate): string {
  const s = Math.max(0, seconds);
  if (s < 60) return t("time.lessThanMinute");
  if (s < 3_600) return t("time.minutes", { n: Math.floor(s / 60) });
  if (s < 86_400) return t("time.hours", { n: Math.floor(s / 3_600) });
  if (s < 172_800) return t("time.dayOne");
  return t("time.days", { n: Math.floor(s / 86_400) });
}
