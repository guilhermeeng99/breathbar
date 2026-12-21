import { useId } from "react";
import { useT } from "@/lib/i18n-context";
import type { LanguagePref, PatchKey } from "@/lib/settings";

type Props = {
  checked: LanguagePref;
  disabled: boolean;
  onPick: (field: PatchKey, value: string) => void;
};

/**
 * The onboarding's language choice (FR-61, SPEC-0016 §3.9) as a row: the
 * title on the left, a segmented control on the right (SPEC-0025 §3.4). The
 * radios stay native; the fieldset takes its name from the visible title.
 * Saving `{ language }` re-renders every window in place.
 */
export function LanguageRow({ checked, disabled, onPick }: Props) {
  const t = useT();
  const titleId = useId();
  const options: { value: LanguagePref; label: string }[] = [
    { value: "system", label: t("settings.language.system") },
    { value: "pt-BR", label: t("settings.language.ptBR") },
    { value: "en", label: t("settings.language.en") },
  ];
  return (
    <div className="bb-row onboarding-language">
      <span id={titleId} className="bb-row-title">
        {t("settings.language.legend")}
      </span>
      <fieldset className="bb-segmented" aria-labelledby={titleId} data-field="language">
        {options.map((o) => (
          <label key={o.value} className="bb-segmented-option">
            <input
              type="radio"
              name="language"
              value={o.value}
              checked={o.value === checked}
              disabled={disabled}
              onChange={() => onPick("language", o.value)}
            />
            {o.label}
          </label>
        ))}
      </fieldset>
    </div>
  );
}
