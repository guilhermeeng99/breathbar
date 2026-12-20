import type { Locale, Translate } from "@/lib/i18n";

/**
 * Integer port of SPEC-0006 §3.3 `format.rs` (SPEC-0009 §3.6), checked
 * against the same `format-vectors.json`. BigInt keeps every division exact.
 * Sections import these; none recreates them.
 */

const KB = 1_000n;
const MB = KB * KB;
const GB = MB * KB;
const TB = GB * KB;
const MIB = 1n << 20n;
const GIB = 1n << 30n;

function separator(locale: Locale): string {
  return locale === "pt-BR" ? "," : ".";
}

function oneDecimal(tenths: bigint, locale: Locale): string {
  return `${tenths / 10n}${separator(locale)}${tenths % 10n}`;
}

/** Bytes as a non-negative integer BigInt (fractions dropped, NaN → 0). */
function toBig(bytes: number): bigint {
  return Number.isFinite(bytes) && bytes > 0 ? BigInt(Math.floor(bytes)) : 0n;
}

/** Free or available disk space: decimal units like Finder, rounded down. */
export function formatDisk(bytes: number, locale: Locale): string {
  const b = toBig(bytes);
  if (b >= TB) return `${oneDecimal(b / (TB / 10n), locale)} TB`;
  if (b >= 10n * GB) return `${b / GB} GB`;
  if (b >= GB) return `${oneDecimal(b / (GB / 10n), locale)} GB`;
  return `${b / MB} MB`;
}

/** Per-app memory: binary units labelled GB/MB like Activity Monitor, rounded. */
export function formatMemory(bytes: number, locale: Locale): string {
  const b = toBig(bytes);
  const mib = (b + MIB / 2n) / MIB;
  if (mib < 1000n) return `${mib} MB`;
  return `${oneDecimal((b * 10n + GIB / 2n) / GIB, locale)} GB`;
}

/** Rounded and clamped to 0–100; NaN → "0%". Same in both locales. */
export function formatPercent(pct: number): string {
  const value = Number.isNaN(pct) ? 0 : Math.round(Math.min(100, Math.max(0, pct)));
  return `${value}%`;
}

const UNIT_KEYS: Readonly<Record<string, string>> = { MB: "mb", GB: "gb", TB: "tb" };

/**
 * A `formatDisk`/`formatMemory` result with its unit written out, for
 * `aria-valuetext` (UX §8): "6,1 GB" → "6,1 gigabytes", "1 MB" → "1 megabyte".
 * Any other text is returned unchanged, with one `console.error`.
 */
export function spokenSize(text: string, t: Translate): string {
  const match = /^(\d+(?:[.,]\d)?) (MB|GB|TB)$/.exec(text);
  const number = match?.[1];
  const unit = match ? UNIT_KEYS[match[2] ?? ""] : undefined;
  if (number === undefined || unit === undefined) {
    console.error(`spokenSize: no known unit in "${text}"`);
    return text;
  }
  return `${number} ${t(`units.${unit}${number === "1" ? "One" : ""}`)}`;
}
