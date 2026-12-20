import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { useOpenTarget } from "@/hooks/use-open-target";
import { useLocale, useT } from "@/lib/i18n-context";
import { type CategoryDto, type CategoryId, revealInFinder, type StorageScanDto } from "@/lib/ipc";
import { COLLAPSED_ROWS, rowSizeText, type ScanPhase, visibleRows } from "@/lib/storage-scan";
import { usePanelStore } from "@/stores/panel-store";

export const LIST_ID = "storage-category-list";
export const HEADING_ID = "storage-categories";

type RowProps = { row: CategoryDto; onFailed: (id: CategoryId) => void };

function Row({ row, onFailed }: RowProps) {
  const t = useT();
  const locale = useLocale();
  const name = t(`storage.category.${row.id}.name`);
  // SPEC-0012's 1 s guard; a rejection is reported to the section's status line.
  const reveal = useOpenTarget(() =>
    revealInFinder(row.id).catch((error: unknown) => {
      onFailed(row.id);
      throw error;
    }),
  );
  return (
    <li className="cat-row">
      <div className="cat-line">
        <span className="cat-name">{name}</span>
        {/* A measured value: `formatDisk`'s units are the same in both locales. */}
        <span className="cat-size tabular" data-user-data>
          {rowSizeText(row, t, locale)}
        </span>
      </div>
      <div className="cat-line2">
        <p className="cat-about text-secondary">{t(`storage.category.${row.id}.about`)}</p>
        {row.revealable && (
          <Button variant="link" className="cat-reveal" onClick={reveal.trigger}>
            {t("storage.scan.reveal")}
            <span className="sr-only">: {name}</span>
          </Button>
        )}
      </div>
    </li>
  );
}

/** Scrolls to the heading and focuses it when the verdict's suggestion asks (§3.6). */
function useFocusRequest() {
  const heading = useRef<HTMLHeadingElement>(null);
  const focus = usePanelStore((s) => s.storageFocus);
  const seen = useRef(focus);
  useEffect(() => {
    if (focus === seen.current) return;
    seen.current = focus;
    const el = heading.current;
    if (!el) return;
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
    el.scrollIntoView?.({ block: "start", behavior: reduce ? "auto" : "smooth" });
    el.focus();
  }, [focus]);
  return heading;
}

type Props = {
  scan: StorageScanDto;
  phase: ScanPhase;
  onRevealFailed: (id: CategoryId) => void;
};

/**
 * "O que mais ocupa espaço" (SPEC-0020 §3.3): the heading, the rows (3, then
 * "Mostrar todas (n)") and the phase texts. Local state, so it is collapsed
 * again on every reopen (SPEC-0009's `viewEpoch` remount).
 */
export function CategoryList({ scan, phase, onRevealFailed }: Props) {
  const t = useT();
  const heading = useFocusRequest();
  const [expanded, setExpanded] = useState(false);
  const rows = scan.result?.categories ?? [];
  const shown = visibleRows(rows, expanded);

  let body;
  if (scan.result === null) {
    const key =
      phase === "running"
        ? "storage.scan.running"
        : phase === "failedNoResult"
          ? "storage.scan.failed"
          : "storage.scan.never";
    body = <p className="cat-note text-secondary">{t(key)}</p>;
  } else if (rows.length === 0) {
    body = <p className="cat-note text-secondary">{t("storage.scan.nothingBig")}</p>;
  } else {
    body = (
      <>
        <ul
          id={LIST_ID}
          className="cat-list"
          // Explicit role: WebKit drops list semantics for `list-style: none`
          // lists, so VoiceOver would not say "list, N items" (AC-15).
          role="list"
          aria-labelledby={HEADING_ID}
          aria-busy={phase === "running" ? true : undefined}
        >
          {shown.map((row) => (
            <Row key={row.id} row={row} onFailed={onRevealFailed} />
          ))}
        </ul>
        {rows.length > COLLAPSED_ROWS && (
          <Button
            variant="link"
            aria-expanded={expanded}
            aria-controls={LIST_ID}
            onClick={() => setExpanded((e) => !e)}
          >
            {expanded ? t("storage.scan.showFewer") : t("storage.scan.showAll", { n: rows.length })}
          </Button>
        )}
      </>
    );
  }

  return (
    <div className="cat">
      <h3 id={HEADING_ID} ref={heading} tabIndex={-1} className="cat-heading text-body">
        {t("storage.scan.heading")}
      </h3>
      {body}
      {phase === "readyAfterFailure" && (
        <p className="cat-note text-secondary">{t("storage.scan.failedKeep")}</p>
      )}
    </div>
  );
}
