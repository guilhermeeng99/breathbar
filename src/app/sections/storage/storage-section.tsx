import { useEffect, useRef, useState } from "react";
import { Section } from "@/components/ui/section";
import { UsageFigure } from "@/components/ui/usage-figure";
import { useLocale, useT } from "@/lib/i18n-context";
import type { CategoryId, StorageDto } from "@/lib/ipc";
import { storageFigure, storageUsedBytes } from "@/lib/storage";
import { usePanelStore } from "@/stores/panel-store";
import { AccessRow } from "./access-row";
import { CategoryList } from "./category-list";
import { ScanStatus, useRescan } from "./scan-status";

/** How long after `panel:shown` a missing disk sample counts as unreadable. */
export const UNAVAILABLE_AFTER_MS = 15_000;

const TITLE_ID = "storage-title";

/**
 * While `waiting` and the panel is open, a timer runs to 15 s after the last
 * `panel:shown` (not after mount: the sampler reads the disk on open, and on
 * the first open this section mounts after the event). Read from the store so
 * a late mount still counts from the open. True once it fired (SPEC-0012 §3.4).
 */
function useUnavailable(waiting: boolean): boolean {
  const shownAt = usePanelStore((s) => s.shownAt);
  const [timedOut, setTimedOut] = useState(false);
  const logged = useRef(false);
  useEffect(() => {
    if (!waiting || shownAt === null) return;
    const remaining = Math.max(0, UNAVAILABLE_AFTER_MS - (Date.now() - shownAt));
    const timer = setTimeout(() => {
      setTimedOut(true);
      if (!logged.current) {
        logged.current = true;
        console.error("storage: no disk sample after 15 s");
      }
    }, remaining);
    return () => clearTimeout(timer);
  }, [waiting, shownAt]);
  return waiting && timedOut;
}

type BodyProps = { storage: StorageDto; onRevealFailed: (id: CategoryId) => void };

/**
 * SPEC-0025 §3.2: the category list in the app cards' format (5 rows and
 * "Outros"), then compact muted lines: the last check's failure,
 * SPEC-0019's "places I can't see" row and the scan line.
 */
function Body({ storage, onRevealFailed }: BodyProps) {
  const t = useT();
  const atUnix = usePanelStore((s) => s.snapshot?.atUnix ?? 0);
  const rescan = useRescan(storage.scan);
  const logged = useRef(false);

  useEffect(() => {
    if (storage.capacity === 0 && !logged.current) {
      logged.current = true;
      console.error("storage: capacity is 0, list not drawn");
    }
  }, [storage.capacity]);

  return (
    <>
      {storage.capacity > 0 && (
        <CategoryList
          scan={storage.scan}
          phase={rescan.phase}
          used={storageUsedBytes(storage)}
          labelledBy={TITLE_ID}
          onRevealFailed={onRevealFailed}
        />
      )}
      {rescan.phase === "readyAfterFailure" && (
        <p className="storage-note text-secondary">{t("storage.scan.failedKeep")}</p>
      )}
      <AccessRow access={storage.access} />
      <ScanStatus scan={storage.scan} atUnix={atUnix} rescan={rescan} />
    </>
  );
}

/** "used / total" in the header (SPEC-0025 §3.2); nothing until the disk is read. */
function Figure({ storage }: { storage: StorageDto | null }) {
  const t = useT();
  const locale = useLocale();
  if (!storage || storage.capacity <= 0) return null;
  return <UsageFigure {...storageFigure(storage, locale, t)} />;
}

/**
 * The Armazenamento section (SPEC-0012 §3.4) as a SPEC-0025 card, laid out
 * like Memória and Processador (owner, 2026-12-21): the header holds
 * "used / total" coloured by level (Finder's free, or the real one when that
 * keeps the disk Critical); the body is the category list with "Outros",
 * then the muted scan lines. No bar, forecast or Detalhes (owner,
 * 2026-12-21: one standard look). The status line carries the last reveal
 * failure.
 */
export function StorageSection() {
  const t = useT();
  const storage = usePanelStore((s) => s.snapshot?.storage ?? null);
  const unavailable = useUnavailable(storage === null);
  const [lastFailure, setLastFailure] = useState<CategoryId | null>(null);
  const status =
    lastFailure === null
      ? ""
      : t("storage.scan.revealFailed", { category: t(`storage.category.${lastFailure}.name`) });
  return (
    <div className="storage" data-level={storage?.level}>
      <Section id={TITLE_ID} title={t("storage.title")} actions={<Figure storage={storage} />}>
        {storage ? (
          <Body storage={storage} onRevealFailed={setLastFailure} />
        ) : (
          <p className="storage-note text-secondary">
            {t(unavailable ? "storage.unavailable" : "storage.reading")}
          </p>
        )}
        <p role="status" aria-live="polite" className="storage-status text-secondary">
          {status}
        </p>
      </Section>
    </div>
  );
}
