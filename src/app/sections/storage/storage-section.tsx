import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Chip } from "@/components/ui/chip";
import { Section } from "@/components/ui/section";
import { useOpenTarget } from "@/hooks/use-open-target";
import { formatDisk } from "@/lib/format";
import { useLocale, useT } from "@/lib/i18n-context";
import { type CategoryId, openSystemSettings, type StorageDto } from "@/lib/ipc";
import { levelWordsKey, storageHeadline, storageSegments } from "@/lib/storage";
import { usePanelStore } from "@/stores/panel-store";
import { AccessRow } from "./access-row";
import { CategoryList } from "./category-list";
import { ScanStatus, useRescan } from "./scan-status";
import { StorageBar } from "./storage-bar";

/** How long after `panel:shown` a missing disk sample counts as unreadable. */
export const UNAVAILABLE_AFTER_MS = 15_000;

const openStorage = () => openSystemSettings("storage");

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

function Details({ storage }: { storage: StorageDto }) {
  const t = useT();
  const locale = useLocale();
  const [open, setOpen] = useState(false);
  const seg = storageSegments(storage);
  return (
    <>
      <Button
        variant="link"
        aria-expanded={open}
        aria-controls="storage-details"
        onClick={() => setOpen((o) => !o)}
      >
        {t("storage.details")}
      </Button>
      {open && (
        <dl id="storage-details" className="storage-legend text-secondary">
          {(["used", "purgeable", "free"] as const).map((name) => (
            <div key={name} className="storage-legend-row">
              <dt>
                <span aria-hidden="true" className={`storage-swatch storage-swatch--${name}`} />
                {t(`storage.legend.${name}`)}
              </dt>
              <dd className="tabular">{formatDisk(seg[name], locale)}</dd>
            </div>
          ))}
        </dl>
      )}
    </>
  );
}

/**
 * SPEC-0020 §3.3: what takes the most space, SPEC-0019's "places I can't
 * see" row in its slot, then when the folders were last checked.
 */
function ScanArea({ storage, onRevealFailed }: BodyProps) {
  const atUnix = usePanelStore((s) => s.snapshot?.atUnix ?? 0);
  const rescan = useRescan(storage.scan);
  return (
    <>
      <CategoryList scan={storage.scan} phase={rescan.phase} onRevealFailed={onRevealFailed} />
      <AccessRow access={storage.access} />
      <ScanStatus scan={storage.scan} atUnix={atUnix} rescan={rescan} />
    </>
  );
}

type BodyProps = { storage: StorageDto; onRevealFailed: (id: CategoryId) => void };

function Body({ storage, onRevealFailed }: BodyProps) {
  const t = useT();
  const locale = useLocale();
  const logged = useRef(false);
  const headline = storageHeadline(storage);
  const words = levelWordsKey(storage.level);
  const free = formatDisk(headline.bytes, locale);
  const days = storage.byRealFree ? null : storage.forecastDays;

  useEffect(() => {
    if (storage.capacity === 0 && !logged.current) {
      logged.current = true;
      console.error("storage: capacity is 0, bar not drawn");
    }
  }, [storage.capacity]);

  return (
    <>
      <div className="storage-row">
        {storage.capacity > 0 && <StorageBar storage={storage} />}
        <p className="storage-headline text-body tabular">
          <span>{t(headline.kind === "realFree" ? "storage.freeReal" : "storage.free", { free })}</span>
          {words && (
            <Chip tone={storage.level === "low" ? "strained" : "critical"}>{t(words)}</Chip>
          )}
        </p>
      </div>
      <p className="storage-secondary text-secondary tabular">
        <span>{t("storage.of", { capacity: formatDisk(storage.capacity, locale) })}</span>
        {days !== null && days > 0 && (
          <>
            {" · "}
            <span>
              {days === 1 ? t("storage.forecastOne") : t("storage.forecast", { days })}
            </span>
          </>
        )}
      </p>
      {headline.kind === "realFree" && (
        <p className="storage-secondary text-secondary">
          {t("storage.realFreeNote", { available: formatDisk(storage.available, locale) })}
        </p>
      )}
      <ScanArea storage={storage} onRevealFailed={onRevealFailed} />
      <Details storage={storage} />
    </>
  );
}

/**
 * The Armazenamento section (SPEC-0012 §3.4): bar, Finder's free number (or
 * the real one when that is what keeps the disk Critical), size and forecast,
 * the level in words, Detalhes and the manage button; SPEC-0020's category
 * list, SPEC-0019's "Lugares que não consigo ver" row and the scan line
 * before Detalhes. The status line carries the last open or reveal failure.
 */
export function StorageSection() {
  const t = useT();
  const storage = usePanelStore((s) => s.snapshot?.storage ?? null);
  const unavailable = useUnavailable(storage === null);
  // "manage" or the category of the last failed reveal: the last failure wins.
  const [lastFailure, setLastFailure] = useState<"manage" | CategoryId | null>(null);
  const manage = useOpenTarget(() =>
    openStorage().catch((error: unknown) => {
      setLastFailure("manage");
      throw error;
    }),
  );
  let status = "";
  if (lastFailure === "manage") {
    if (manage.failed) status = t("storage.openFailed");
  } else if (lastFailure !== null) {
    status = t("storage.scan.revealFailed", { category: t(`storage.category.${lastFailure}.name`) });
  }
  return (
    <div className="storage" data-level={storage?.level}>
      <Section
        id="storage-title"
        title={t("storage.title")}
        actions={
          <Button variant="link" onClick={manage.trigger}>
            {t("storage.manage")}
          </Button>
        }
      >
        {storage ? (
          <Body storage={storage} onRevealFailed={setLastFailure} />
        ) : (
          <p className="storage-secondary text-secondary">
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
