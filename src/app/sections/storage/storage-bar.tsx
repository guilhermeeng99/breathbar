import { useLocale, useT } from "@/lib/i18n-context";
import type { StorageDto } from "@/lib/ipc";
import { meterText, type Segments, storageSegments, usedPercent } from "@/lib/storage";

const ORDER = ["used", "purgeable", "free"] as const;

/**
 * The three-segment disk meter (SPEC-0012 §3.5): used, purgeable (stripes),
 * free, in that order. Widths go through the `style` prop (CSSOM, allowed by
 * the CSP). A non-empty segment is at least 2 px wide (`.min-seg`).
 */
export function StorageBar({ storage }: { storage: StorageDto }) {
  const t = useT();
  const locale = useLocale();
  const segments: Segments = storageSegments(storage);
  return (
    <div
      role="meter"
      aria-label={t("storage.meterLabel")}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={usedPercent(storage)}
      aria-valuetext={meterText(storage, locale, t)}
      data-level={storage.level}
      className="storage-bar"
    >
      {ORDER.map((name) => {
        const bytes = segments[name];
        const classes = ["storage-seg", `storage-seg--${name}`, bytes > 0 ? "min-seg" : ""];
        return (
          <span
            key={name}
            aria-hidden="true"
            data-empty={bytes > 0 ? undefined : ""}
            className={classes.filter(Boolean).join(" ")}
            style={{ flexBasis: `${(bytes / storage.capacity) * 100}%` }}
          />
        );
      })}
    </div>
  );
}
