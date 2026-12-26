import { Fragment, useId } from "react";
import { Check } from "@/components/ui/icons";
import { useT } from "@/lib/i18n-context";
import { OS, type Os } from "@/lib/os";
import { DISPLAY_MODES, type PatchKey, type Settings, TRAY_METRICS } from "@/lib/settings";
import { SegmentedRow } from "./rows";

type Props = {
  shown: Settings;
  disabled: boolean;
  onPick: (field: PatchKey, value: string) => void;
  /** Tests only. */
  os?: Os;
};

/**
 * The "Barra de menus" page (SPEC-0013 §3.10, SPEC-0017 §3.6, SPEC-0025
 * §3.3): the display modes A–D as a card of radio rows (the native radio is
 * visually hidden but focusable; a check marks the chosen row), the number
 * shown while C is chosen, and the notch note as D's subtitle. Windows and
 * Linux show no text beside the icon, so there is nothing to choose there,
 * only the note that says so (SPEC-0033 §3.2).
 */
export function MenuBarPage({ shown, disabled, onPick, os = OS }: Props) {
  const t = useT();
  const id = useId();
  const labelId = `${id}-label`;
  const dNoteId = `${id}-d-note`;
  if (os !== "macos") {
    return (
      <section className="settings-group" aria-labelledby={labelId}>
        <h2 id={labelId} className="bb-group-label">
          {t("settings.display.legend")}
        </h2>
        <div className="bb-rows">
          <div className="bb-row">
            <p className="bb-row-title">{t("settings.display.dNote")}</p>
          </div>
        </div>
      </section>
    );
  }
  return (
    <section className="settings-group" aria-labelledby={labelId}>
      <h2 id={labelId} className="bb-group-label">
        {t("settings.display.legend")}
      </h2>
      <fieldset className="bb-rows settings-choices" aria-labelledby={labelId} data-field="displayMode">
        {DISPLAY_MODES.map((mode) => {
          const checked = shown.displayMode === mode;
          const isD = mode === "d";
          return (
            <Fragment key={mode}>
              <div className="bb-row settings-choice">
                <div className="bb-row-text">
                  <label className="settings-choice-label">
                    <input
                      type="radio"
                      className="settings-choice-input"
                      name="displayMode"
                      value={mode}
                      checked={checked}
                      disabled={disabled}
                      aria-describedby={isD ? dNoteId : undefined}
                      onChange={() => onPick("displayMode", mode)}
                    />
                    <span className="bb-row-title">{t(`settings.display.${mode}`)}</span>
                  </label>
                  {isD && (
                    <p id={dNoteId} className="bb-row-sub">
                      {t("settings.display.dNote")}
                    </p>
                  )}
                </div>
                {checked && <Check aria-hidden="true" className="settings-choice-check" />}
              </div>
              {/* Right under C, only while C is the shown mode; the stored metric applies. */}
              {mode === "c" && checked && (
                <SegmentedRow
                  className="settings-choice-detail"
                  field="trayMetric"
                  label={t("settings.display.metric.legend")}
                  checked={shown.trayMetric}
                  disabled={disabled}
                  onPick={onPick}
                  options={TRAY_METRICS.map((m) => ({ value: m, label: t(`settings.display.metric.${m}`) }))}
                />
              )}
            </Fragment>
          );
        })}
      </fieldset>
    </section>
  );
}
