import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Chip } from "@/components/ui/chip";
import { Section } from "@/components/ui/section";
import { useOpenTarget } from "@/hooks/use-open-target";
import { formatDisk } from "@/lib/format";
import { useLocale, useT } from "@/lib/i18n-context";
import { openSystemSettings, type StorageDto } from "@/lib/ipc";
import { levelWordsKey, storageHeadline, storageSegments } from "@/lib/storage";
import { usePanelStore } from "@/stores/panel-store";
import { StorageBar } from "./storage-bar";

/** How long after `panel:shown` a missing disk sample counts as unreadable. */
export const UNAVAILABLE_AFTER_MS = 15_000;

const openStorage = () => openSystemSettings("storage");

/**
 * While `waiting`, a 15 s timer starts on every `panel:shown` (not on mount:
 * the sampler reads the disk on open). True once it fired (SPEC-0012 §3.4).
 */
function useUnavailable(waiting: boolean): boolean {
  const [timedOut, setTimedOut] = useState(false);
  const logged = useRef(false);
  useEffect(() => {
    if (!waiting) return;
    let cancelled = false;
    let unlisten: UnlistenFn | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    listen("panel:shown", () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        setTimedOut(true);
        if (!logged.current) {
          logged.current = true;
          console.error("storage: no disk sample after 15 s");
        }
      }, UNAVAILABLE_AFTER_MS);
    }).then(
      (u) => (cancelled ? u() : (unlisten = u)),
      (error: unknown) => console.error("storage: listen failed", error),
    );
    return () => {
      cancelled = true;
      clearTimeout(timer);
      unlisten?.();
    };
  }, [waiting]);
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

function Body({ storage }: { storage: StorageDto }) {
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
      <Details storage={storage} />
    </>
  );
}

/**
 * The Armazenamento section (SPEC-0012 §3.4): bar, Finder's free number (or
 * the real one when that is what keeps the disk Critical), size and forecast,
 * the level in words, Detalhes and the manage button.
 */
export function StorageSection() {
  const t = useT();
  const storage = usePanelStore((s) => s.snapshot?.storage ?? null);
  const unavailable = useUnavailable(storage === null);
  const manage = useOpenTarget(openStorage);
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
          <Body storage={storage} />
        ) : (
          <p className="storage-secondary text-secondary">
            {t(unavailable ? "storage.unavailable" : "storage.reading")}
          </p>
        )}
        <p role="status" aria-live="polite" className="storage-status text-secondary">
          {manage.failed ? t("storage.openFailed") : ""}
        </p>
      </Section>
    </div>
  );
}
