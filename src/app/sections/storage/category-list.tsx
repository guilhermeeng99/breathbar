import type { ComponentType } from "react";
import { Button } from "@/components/ui/button";
import {
  AppWindow,
  Archive,
  Container,
  Download,
  FolderCode,
  FolderOpen,
  Hammer,
  HardDrive,
  History,
  Mail,
  Package,
  RefreshCw,
  Smartphone,
  Trash2,
} from "@/components/ui/icons";
import { Meter } from "@/components/ui/meter";
import { useOpenTarget } from "@/hooks/use-open-target";
import { formatDisk, spokenSize } from "@/lib/format";
import { useLocale, useT } from "@/lib/i18n-context";
import { type CategoryDto, type CategoryId, revealInFinder, type StorageScanDto } from "@/lib/ipc";
import { othersBytes, rowSizeShort, rowSizeText, type ScanPhase, shownRows } from "@/lib/storage-scan";
import { AggregateRow } from "../top-apps/app-row";

export const LIST_ID = "storage-category-list";

type Glyph = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" }>;

/** One muted glyph per category, in the app rows' icon column (SPEC-0025 §3.2). */
const GLYPHS: Record<CategoryId, Glyph> = {
  trash: Trash2,
  downloads: Download,
  appCaches: Package,
  deviceBackups: Smartphone,
  docker: Container,
  xcode: Hammer,
  nodeModules: FolderCode,
  packageCaches: Archive,
  mailMessages: Mail,
  localSnapshots: History,
  systemUpdates: RefreshCw,
  wsl: HardDrive,
  sandboxedApps: AppWindow,
  systemLogs: History,
};

type RowProps = {
  row: CategoryDto & { bytes: number };
  max: number;
  onFailed: (id: CategoryId) => void;
};

/**
 * One category in the app rows' grid (top-apps.css): glyph | name | bar |
 * size | "Mostrar no Finder" (an icon button where the app rows have their
 * chevron; empty when Rust can't reveal the category).
 */
function Row({ row, max, onFailed }: RowProps) {
  const t = useT();
  const locale = useLocale();
  const name = t(`storage.category.${row.id}.name`);
  const Icon = GLYPHS[row.id];
  const spoken = spokenSize(formatDisk(row.bytes, locale), t);
  // SPEC-0012's 1 s guard; a rejection is reported to the section's status line.
  const reveal = useOpenTarget(() =>
    revealInFinder(row.id).catch((error: unknown) => {
      onFailed(row.id);
      throw error;
    }),
  );
  return (
    <li className="apps-row">
      <span className="apps-head">
        <Icon className="apps-icon apps-glyph" aria-hidden="true" />
        <span className="apps-name" title={name}>
          {name}
        </span>
      </span>
      <span className="apps-bar" data-nonzero={row.bytes > 0 || undefined}>
        <Meter
          value={row.bytes}
          max={max}
          label={name}
          valueText={row.complete ? spoken : t("storage.scan.atLeast", { size: spoken })}
        />
      </span>
      {/* A measured value: `formatDisk`'s units are the same in both locales. */}
      <span className="apps-value text-body tabular" data-user-data>
        {row.complete ? (
          rowSizeText(row, t, locale)
        ) : (
          <>
            <span aria-hidden="true">{rowSizeShort(row, t, locale)}</span>
            <span className="sr-only">{rowSizeText(row, t, locale)}</span>
          </>
        )}
      </span>
      {row.revealable && (
        <Button
          variant="icon"
          className="storage-reveal"
          aria-label={`${t("storage.scan.reveal")}: ${name}`}
          title={t("storage.scan.reveal")}
          onClick={reveal.trigger}
        >
          <FolderOpen className="bb-icon" aria-hidden="true" />
        </Button>
      )}
    </li>
  );
}

type Props = {
  scan: StorageScanDto;
  phase: ScanPhase;
  /** The header's used bytes (`storageUsedBytes`); "Outros" is the rest. */
  used: number;
  /** The card's `h2` id: the list is named by it, like the app cards. */
  labelledBy: string;
  onRevealFailed: (id: CategoryId) => void;
};

/**
 * The Storage card's list (SPEC-0025 §3.2, owner 2026-12-21: "like Memory
 * and Processor"): the 5 largest categories of SPEC-0020's scan in the app
 * rows' format, then a muted "Outros" so the rows add up to the header's
 * used number. Count-only rows (`localSnapshots`) are not listed: their
 * space is in "Outros". Before the first scan "Outros" is the whole disk.
 */
export function CategoryList({ scan, phase, used, labelledBy, onRevealFailed }: Props) {
  const t = useT();
  const locale = useLocale();
  const rows = shownRows(scan.result?.categories ?? []);
  const max = Math.max(0, ...rows.map((r) => r.bytes));
  const rest = othersBytes(used, rows);
  return (
    <ul
      id={LIST_ID}
      className="apps-list storage-list"
      // Explicit role: WebKit drops list semantics for `list-style: none`
      // lists, so VoiceOver would not say "list, N items" (AC-15).
      role="list"
      aria-labelledby={labelledBy}
      aria-busy={phase === "running" ? true : undefined}
    >
      {rows.map((row) => (
        <Row key={row.id} row={row} max={max} onFailed={onRevealFailed} />
      ))}
      <AggregateRow
        kind="others"
        label={t("storage.others")}
        value={t("storage.othersValue", { size: formatDisk(rest, locale) })}
        note={t("storage.othersNote")}
        idBase={`${LIST_ID}-others`}
      />
    </ul>
  );
}
