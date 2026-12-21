import { useT } from "@/lib/i18n-context";
import type { LanguagePref, PatchKey } from "@/lib/settings";
import { SegmentedRow } from "./rows";

type Props = {
  checked: LanguagePref;
  disabled: boolean;
  onPick: (field: PatchKey, value: string) => void;
};

/**
 * The language choice (FR-61), in the Settings window and the onboarding
 * (SPEC-0016 §3.9): a row with a segmented control (SPEC-0025 §3.3); put it
 * in a `bb-rows` card. Saving `{ language }` re-renders every window in place
 * through `settings:changed`.
 */
export function LanguageFieldset({ checked, disabled, onPick }: Props) {
  const t = useT();
  return (
    <SegmentedRow
      field="language"
      label={t("settings.language.legend")}
      checked={checked}
      disabled={disabled}
      onPick={onPick}
      options={[
        { value: "system", label: t("settings.language.system") },
        { value: "pt-BR", label: t("settings.language.ptBR") },
        { value: "en", label: t("settings.language.en") },
      ]}
    />
  );
}
