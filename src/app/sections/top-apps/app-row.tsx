import type { KeyboardEvent, ReactNode } from "react";
import { AppWindow, ChevronDown, ChevronRight, Ellipsis, Settings } from "@/components/ui/icons";
import { Meter } from "@/components/ui/meter";
import { useLocale, useT } from "@/lib/i18n-context";
import type { AppRowDto } from "@/lib/ipc";
import { type Dimension, meterText, valueOf, valueText } from "@/lib/top-apps";
import { ProcessList } from "./process-list";

type Props = {
  row: AppRowDto;
  dim: Dimension;
  /** The largest shown value (rule 4). */
  max: number;
  ramBytes: number;
  /** `undefined` = not loaded yet (empty slot), `null` = no icon (glyph). */
  icon: string | null | undefined;
  expanded: boolean;
  onToggle: (key: string, open: boolean) => void;
  onFocusRow: (key: string) => void;
  /** The row's button is being removed while it has focus (rule 8 handoff). */
  onFocusedUnmount: (key: string) => void;
  /** Roving tab stop: 0 for the list's one stop, else -1. */
  tabIndex: number;
  /** Unique per row within the section (ids for ARIA). */
  idBase: string;
};

function AppIcon({ icon }: { icon: string | null | undefined }) {
  if (icon === undefined) return <span className="apps-icon" aria-hidden="true" />;
  if (icon === null) return <AppWindow className="apps-icon apps-glyph" aria-hidden="true" />;
  return <img className="apps-icon" src={icon} alt="" />;
}

/**
 * One app row (SPEC-0011 §3.6): the disclosure button holds only icon, name
 * and chevron, so its accessible name is the app name; the meter and the
 * value are its siblings. Rows with one process have no button.
 */
export function AppRow(props: Props) {
  const { row, dim, max, ramBytes, icon, expanded, onToggle, onFocusRow, onFocusedUnmount, tabIndex, idBase } =
    props;
  const t = useT();
  const locale = useLocale();
  const expandable = row.processCount >= 2;
  const valueId = `${idBase}-v`;
  const listId = `${idBase}-p`;
  const value = valueOf(row, dim);

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.altKey || event.metaKey || event.ctrlKey) return;
    if (event.key === "ArrowRight" && !expanded) {
      event.preventDefault();
      onToggle(row.key, true);
    } else if (event.key === "ArrowLeft" && expanded) {
      event.preventDefault();
      onToggle(row.key, false);
    }
  };

  const head: ReactNode = (
    <>
      <AppIcon icon={icon} />
      <span className="apps-name" title={row.name} data-user-data>
        {row.name}
      </span>
      {expandable &&
        (expanded ? (
          <ChevronDown className="apps-chevron bb-icon" aria-hidden="true" />
        ) : (
          <ChevronRight className="apps-chevron bb-icon" aria-hidden="true" />
        ))}
    </>
  );

  return (
    <li className="apps-row" data-key={row.key}>
      {expandable ? (
        <button
          type="button"
          className="apps-head apps-head--button"
          data-nav-item
          tabIndex={tabIndex}
          aria-expanded={expanded}
          aria-controls={listId}
          aria-describedby={valueId}
          onClick={() => onToggle(row.key, !expanded)}
          onKeyDown={onKeyDown}
          onFocus={() => onFocusRow(row.key)}
          ref={(el) => () => {
            // Ref cleanup runs before React detaches the node, so focus is still on it.
            if (el !== null && document.activeElement === el) onFocusedUnmount(row.key);
          }}
        >
          {head}
        </button>
      ) : (
        <span className="apps-head">{head}</span>
      )}
      <span className="apps-bar" data-nonzero={value > 0 || undefined}>
        <Meter value={value} max={max} label={row.name} valueText={meterText(row, dim, ramBytes, locale, t)} />
      </span>
      <span id={valueId} className="apps-value text-body tabular">
        {valueText(value, dim, locale, t)}
      </span>
      {expandable && <ProcessList id={listId} row={row} dim={dim} hidden={!expanded} />}
    </li>
  );
}

type AggregateProps = {
  kind: "others" | "system";
  label: string;
  value: string;
  /** Accessible description ("23 outros apps", the system note). */
  note: string;
  idBase: string;
};

/** "Outros apps" and "macOS (sistema)": glyph, name, value; no bar, no chevron. */
export function AggregateRow({ kind, label, value, note, idBase }: AggregateProps) {
  const Glyph = kind === "others" ? Ellipsis : Settings;
  const noteId = `${idBase}-n`;
  return (
    <li className={`apps-row apps-row--${kind}`} aria-describedby={noteId}>
      <span className="apps-head">
        <Glyph className="apps-icon apps-glyph" aria-hidden="true" />
        <span className="apps-name" title={label}>
          {label}
        </span>
      </span>
      <span className="apps-value text-body tabular">{value}</span>
      <span id={noteId} className="sr-only">
        {note}
      </span>
    </li>
  );
}
