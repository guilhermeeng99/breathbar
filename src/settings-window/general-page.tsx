import { LoginItemSwitch } from "@/components/login-item-switch";
import { useT } from "@/lib/i18n-context";
import type { PatchKey, Settings } from "@/lib/settings";
import { TEXT_SIZES } from "@/lib/text-size";
import { LanguageFieldset } from "./language-fieldset";
import { SegmentedRow } from "./rows";

type Props = {
  shown: Settings;
  disabled: boolean;
  onPick: (field: PatchKey, value: string) => void;
};

/**
 * The "Geral" page (SPEC-0025 §3.3): one card with the text size (FR-62) and
 * the language (FR-61) as segmented controls, and "Abrir ao iniciar sessão"
 * (SPEC-0016 §3.10) as a switch.
 */
export function GeneralPage({ shown, disabled, onPick }: Props) {
  const t = useT();
  return (
    <div className="bb-rows">
      <SegmentedRow
        field="textSize"
        label={t("settings.textSize.legend")}
        checked={shown.textSize}
        disabled={disabled}
        onPick={onPick}
        options={TEXT_SIZES.map((size) => ({ value: size, label: t(`settings.textSize.${size}`) }))}
      />
      <LanguageFieldset checked={shown.language} disabled={disabled} onPick={onPick} />
      <LoginItemSwitch />
    </div>
  );
}
