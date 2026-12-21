import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { OPEN_GUARD_MS } from "@/hooks/use-open-target";
import { elapsed, formatDuration } from "@/lib/duration";
import { useT } from "@/lib/i18n-context";
import { rescanStorage, type StorageScanDto } from "@/lib/ipc";
import { ackDone, type HeldAck, type ScanPhase, scanPhase } from "@/lib/storage-scan";

type Announcement = "" | "storage.scan.running" | "storage.scan.done" | "storage.scan.failed";

export type Rescan = {
  phase: ScanPhase;
  /** "Verificar de novo": nothing while running or within 1 s of the last call. */
  trigger: () => void;
  /** The `sr-only` status text key; only for a scan the user started. */
  announcement: Announcement;
};

/**
 * The rescan ack and the phase both the list and the scan line show
 * (SPEC-0020 §3.3, §3.5). Local state: a remount drops the ack (the scan
 * itself continues in Rust) and clears the announcement.
 */
export function useRescan(scan: StorageScanDto): Rescan {
  const [ack, setAck] = useState<HeldAck | null>(null);
  const [announcement, setAnnouncement] = useState<Announcement>("");
  const lastSent = useRef<number | null>(null);
  /** idle → requested (click sent) → held (ack kept) → idle (announced). */
  const step = useRef<"idle" | "requested" | "held">("idle");
  const phase = scanPhase(scan, ack, Date.now());

  // Each snapshot: drop an answered, expired or never-held ack.
  useEffect(() => {
    if (ack !== null && ackDone(scan, ack, Date.now())) setAck(null);
  }, [scan, ack]);

  // The user's scan has ended: "Pastas verificadas." or the failure text.
  useEffect(() => {
    if (step.current !== "held" || ack !== null || phase === "running") return;
    step.current = "idle";
    setAnnouncement(scan.failed ? "storage.scan.failed" : "storage.scan.done");
  }, [ack, phase, scan.failed]);

  const phaseRef = useRef(phase);
  phaseRef.current = phase;
  const trigger = useCallback(() => {
    const now = Date.now();
    if (phaseRef.current === "running") return;
    if (lastSent.current !== null && now - lastSent.current < OPEN_GUARD_MS) return;
    lastSent.current = now;
    step.current = "requested";
    setAnnouncement("storage.scan.running");
    rescanStorage().then(
      (reply) => {
        if (reply.outcome === "tooSoon") {
          // The result shown is already fresh.
          step.current = "idle";
          setAnnouncement("storage.scan.done");
          return;
        }
        step.current = "held";
        setAck({ ...reply, heldAtMs: Date.now() });
      },
      (error: unknown) => {
        console.error("storage: rescan_storage failed", error);
        step.current = "idle";
        setAnnouncement("storage.scan.failed");
      },
    );
  }, []);

  return { phase, trigger, announcement };
}

type Props = {
  scan: StorageScanDto;
  /** The snapshot's `atUnix` (Rust's clock, like `finishedAtUnix`). */
  atUnix: number;
  rescan: Rescan;
};

/**
 * "Verificado há 3 h" ("Ainda não verifiquei.", "Verificando as pastas…",
 * the failure text) muted on the left, a compact "Verificar de novo" button
 * on the right (SPEC-0025), and the always-present `sr-only` status line
 * (SPEC-0020 §3.3). The visible line is not live. While running,
 * the button stays in the DOM, `aria-disabled` (focus kept), but is hidden
 * unless it has keyboard focus, so the line never offers an action it ignores.
 */
export function ScanStatus({ scan, atUnix, rescan }: Props) {
  const t = useT();
  const { phase } = rescan;
  const running = phase === "running";
  const label =
    phase === "failedNoResult"
      ? "storage.scan.retry"
      : scan.result === null
        ? "storage.scan.scanNow"
        : "storage.scan.rescan";
  let lead = null;
  if (running) {
    // Shown once, here (owner's Mac check, 2026-12-20).
    lead = <span>{t("storage.scan.running")}</span>;
  } else if (scan.result === null) {
    // SPEC-0025: no result yet, so the list is only "Outros"; one muted line.
    lead = <span>{t(phase === "failedNoResult" ? "storage.scan.failed" : "storage.scan.never")}</span>;
  } else {
    const seconds = elapsed(scan.result.finishedAtUnix, atUnix);
    lead = (
      <time dateTime={`PT${seconds}S`}>
        {t("storage.scan.lastChecked", { duration: formatDuration(seconds, t) })}
      </time>
    );
  }
  return (
    <>
      <p className="scan-line text-secondary">
        {lead}
        {/* While running the button is only visible with keyboard focus (storage.css). */}
        <Button
          variant="secondary"
          className="scan-button storage-compact"
          aria-disabled={running ? true : undefined}
          onClick={rescan.trigger}
        >
          {t(label)}
        </Button>
      </p>
      <p role="status" aria-live="polite" className="sr-only">
        {rescan.announcement ? t(rescan.announcement) : ""}
      </p>
    </>
  );
}
