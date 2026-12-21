import { formatDisk } from "@/lib/format";
import type { Locale, Translate } from "@/lib/i18n";
import type { CategoryDto, RescanAck, StorageScanDto } from "@/lib/ipc";

/**
 * The storage section's category list and scan line (SPEC-0020 §3.3), pure.
 */

/** What the list and the scan line show; the first matching row of §3.3 wins. */
export type ScanPhase = "running" | "failedNoResult" | "readyAfterFailure" | "ready" | "never";

/** A rescan click's ack, held in the component with the local time it arrived. */
export type HeldAck = RescanAck & { heldAtMs: number };

/** Category rows the Storage card lists before "Outros" (SPEC-0025 §3.2). */
export const SHOWN_ROWS = 5;

/** A held ack with no newer attempt and `running: false` is dropped after this. */
export const ACK_TIMEOUT_MS = 10_000;

/** Only `started` and `alreadyRunning` are held (§3.5). */
export function isHeld(ack: HeldAck | null): ack is HeldAck {
  return ack !== null && ack.outcome !== "tooSoon";
}

/** A newer attempt has ended since the ack (`null` is older than any ack). */
function answered(scan: StorageScanDto, ack: HeldAck): boolean {
  return !scan.running && scan.lastAttemptUnix !== null && scan.lastAttemptUnix >= ack.startedAtUnix;
}

/** ~10 s after the ack the snapshot shows no scan and no newer attempt. */
function expired(scan: StorageScanDto, ack: HeldAck, nowMs: number): boolean {
  return !scan.running && nowMs - ack.heldAtMs >= ACK_TIMEOUT_MS;
}

/** Whether the component should drop `ack` now: answered, expired or never held. */
export function ackDone(scan: StorageScanDto, ack: HeldAck | null, nowMs: number): boolean {
  if (ack === null) return false;
  return !isHeld(ack) || answered(scan, ack) || expired(scan, ack, nowMs);
}

/** §3.3's table: running > failedNoResult > readyAfterFailure > ready > never. */
export function scanPhase(scan: StorageScanDto, ack: HeldAck | null, nowMs: number): ScanPhase {
  const ackRunning =
    isHeld(ack) &&
    !expired(scan, ack, nowMs) &&
    (scan.lastAttemptUnix === null || scan.lastAttemptUnix < ack.startedAtUnix);
  if (scan.running || ackRunning) return "running";
  if (scan.failed && scan.result === null) return "failedNoResult";
  if (scan.result !== null && scan.failed) return "readyAfterFailure";
  if (scan.result !== null) return "ready";
  return "never";
}

/**
 * The rows the Storage card lists (SPEC-0025 §3.2): the first 5 with a size,
 * in Rust's order. Count-only rows (`localSnapshots`, `bytes: null`) are not
 * listed; their space is part of "Outros".
 */
export function shownRows(rows: readonly CategoryDto[]): (CategoryDto & { bytes: number })[] {
  return rows.filter((r): r is CategoryDto & { bytes: number } => r.bytes !== null).slice(0, SHOWN_ROWS);
}

/**
 * "Outros": the header's used bytes minus the listed rows, never below 0, so
 * the rows and "Outros" add up to the header (SPEC-0025 §3.2). Approximate:
 * the scan is older than the disk sample and some rows are lower bounds.
 */
export function othersBytes(used: number, shown: readonly { bytes: number }[]): number {
  return Math.max(0, used - shown.reduce((sum, r) => sum + r.bytes, 0));
}

/** "30 GB" or "pelo menos 12 GB" for a listed (sized) row: the spoken form. */
export function rowSizeText(row: { bytes: number; complete: boolean }, t: Translate, locale: Locale): string {
  const size = formatDisk(row.bytes, locale);
  return row.complete ? size : t("storage.scan.atLeast", { size });
}

/**
 * The visible form: "30 GB" or "≥ 12 GB" (SPEC-0025), so the value column
 * stays as narrow as the app cards' and the names are not cut.
 */
export function rowSizeShort(row: { bytes: number; complete: boolean }, t: Translate, locale: Locale): string {
  const size = formatDisk(row.bytes, locale);
  return row.complete ? size : t("storage.scan.atLeastShort", { size });
}
