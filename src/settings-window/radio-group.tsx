import { Fragment, type ReactNode } from "react";
import type { PatchKey } from "@/lib/settings";

export type Option = {
  value: string;
  label: string;
  /** `aria-describedby` of the radio. */
  describedBy?: string;
  /** Shown right after the option (nested group, note). */
  after?: ReactNode;
};

type Props = {
  field: PatchKey;
  legend: string;
  options: Option[];
  checked: string;
  disabled: boolean;
  onPick: (field: PatchKey, value: string) => void;
  /** The checked radio of the first group, for initial focus. */
  checkedRef?: (el: HTMLInputElement | null) => void;
  /** A group nested inside another option (the mode C metric). */
  nested?: boolean;
};

/** A `<fieldset>` of native radios for one setting (SPEC-0013 §3.10). */
export function RadioGroup({ field, legend, options, checked, disabled, onPick, checkedRef, nested }: Props) {
  return (
    <fieldset className={nested ? "settings-group settings-subgroup" : "settings-group"} data-field={field}>
      <legend className={nested ? "settings-legend settings-sublegend" : "settings-legend"}>{legend}</legend>
      {options.map((o) => {
        const isChecked = o.value === checked;
        return (
          <Fragment key={o.value}>
            <label className="settings-option bb-hit">
              <input
                type="radio"
                name={field}
                value={o.value}
                checked={isChecked}
                disabled={disabled}
                aria-describedby={o.describedBy}
                onChange={() => onPick(field, o.value)}
                ref={isChecked ? checkedRef : undefined}
              />
              <span>{o.label}</span>
            </label>
            {o.after}
          </Fragment>
        );
      })}
    </fieldset>
  );
}
