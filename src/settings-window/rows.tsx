import { type ReactNode, useId } from "react";
import type { PatchKey } from "@/lib/settings";

/**
 * Row building blocks for the Settings pages (SPEC-0025 §3.3, §3.4): rows sit
 * in a `bb-rows` card; a row is its title (and a muted subtitle) on the left
 * and its control on the right.
 */

type SwitchRowProps = {
  label: string;
  /** The muted subtitle; it also describes the switch. */
  sub?: string;
  checked: boolean;
  disabled: boolean;
  onChange: (on: boolean) => void;
  name?: string;
  busy?: boolean;
  /** Overrides the description (default: the subtitle). */
  describedBy?: string;
  /** The subtitle's id, when the caller needs it (default: generated). */
  subId?: string;
  /** Shown under the subtitle (notes, alerts, a button). */
  children?: ReactNode;
};

/** An on/off row: a native checkbox with `role="switch"`, labelled by the title. */
export function SwitchRow({ label, sub, checked, disabled, onChange, name, busy, describedBy, subId, children }: SwitchRowProps) {
  const id = useId();
  const hintId = subId ?? `${id}-sub`;
  return (
    <div className="bb-row">
      <div className="bb-row-text">
        <label htmlFor={id} className="bb-row-title">
          {label}
        </label>
        {sub !== undefined && (
          <p id={hintId} className="bb-row-sub">
            {sub}
          </p>
        )}
        {children}
      </div>
      <input
        id={id}
        type="checkbox"
        role="switch"
        className="bb-switch"
        name={name}
        checked={checked}
        disabled={disabled}
        aria-busy={busy || undefined}
        aria-describedby={describedBy ?? (sub !== undefined ? hintId : undefined)}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
    </div>
  );
}

export type Choice = { value: string; label: string };

type SegmentedRowProps = {
  field: PatchKey;
  label: string;
  options: readonly Choice[];
  checked: string;
  disabled: boolean;
  onPick: (field: PatchKey, value: string) => void;
  className?: string;
};

/**
 * A setting with two to four short choices: the title on the left, a
 * segmented control (a fieldset of native radios named by the title) on the
 * right.
 */
export function SegmentedRow({ field, label, options, checked, disabled, onPick, className }: SegmentedRowProps) {
  const id = useId();
  return (
    <div className={className ? `bb-row ${className}` : "bb-row"} data-field={field}>
      <span id={id} className="bb-row-title">
        {label}
      </span>
      <fieldset className="bb-segmented" aria-labelledby={id}>
        {options.map((o) => (
          <label key={o.value} className="bb-segmented-option">
            <input
              type="radio"
              name={field}
              value={o.value}
              checked={o.value === checked}
              disabled={disabled}
              onChange={() => onPick(field, o.value)}
            />
            {o.label}
          </label>
        ))}
      </fieldset>
    </div>
  );
}

type GroupProps = {
  /** The uppercase label above the card; also names the region. */
  label: string;
  children: ReactNode;
};

/** A titled group of a page: a `bb-group-label` heading above its content. */
export function Group({ label, children }: GroupProps) {
  const id = useId();
  return (
    <section className="settings-group" aria-labelledby={id}>
      <h2 id={id} className="bb-group-label">
        {label}
      </h2>
      {children}
    </section>
  );
}
