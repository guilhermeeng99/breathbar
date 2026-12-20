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

/** Rows shown while the list is collapsed. */
export const COLLAPSED_ROWS = 3;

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

/** The first 3 rows while collapsed, all when expanded. */
export function visibleRows<T>(rows: readonly T[], expanded: boolean): readonly T[] {
  return expanded ? rows : rows.slice(0, COLLAPSED_ROWS);
}

/** "30 GB", "pelo menos 12 GB", "3 cópias" / "1 cópia". */
export function rowSizeText(row: CategoryDto, t: Translate, locale: Locale): string {
  if (row.bytes === null) {
    const n = row.count ?? 0;
    return n === 1 ? t("storage.scan.copiesOne") : t("storage.scan.copies", { n });
  }
  const size = formatDisk(row.bytes, locale);
  return row.complete ? size : t("storage.scan.atLeast", { size });
}
