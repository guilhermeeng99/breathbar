import { useId } from "react";
import { useT } from "@/lib/i18n-context";
import type { Dimension } from "@/lib/top-apps";

type Props = {
  value: Dimension;
  onChange: (value: Dimension) => void;
};

const OPTIONS: readonly Dimension[] = ["memory", "cpu"];

/**
 * "Memória | Processador" (SPEC-0011 §3.6): native radios in a fieldset, so
 * the arrow keys move between them natively and Tab stops once.
 */
export function DimensionSwitch({ value, onChange }: Props) {
  const t = useT();
  const name = useId();
  return (
    <fieldset className="apps-switch">
      <legend className="sr-only">{t("apps.switch.label")}</legend>
      {OPTIONS.map((option) => (
        <label key={option} className="apps-switch-option text-secondary">
          <input
            type="radio"
            name={name}
            value={option}
            checked={value === option}
            onChange={() => onChange(option)}
            data-apps-switch
          />
          <span>{t(`apps.switch.${option}`)}</span>
        </label>
      ))}
    </fieldset>
  );
}
