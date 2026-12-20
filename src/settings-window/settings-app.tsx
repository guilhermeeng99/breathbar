import { invoke } from "@tauri-apps/api/core";
import { type ReactNode, useCallback, useEffect, useRef } from "react";
import { LoginItemSwitch } from "@/components/login-item-switch";
import { useSettingsEditor } from "@/hooks/use-settings-editor";
import { useT } from "@/lib/i18n-context";
import { TRAY_METRICS } from "@/lib/settings";
import { TEXT_SIZES } from "@/lib/text-size";
import { AboutSection } from "./about-section";
import { LanguageFieldset } from "./language-fieldset";
import { NotificationsGroup } from "./notifications-group";
import { RadioGroup as Group } from "./radio-group";
import { StorageFieldset } from "./storage-fieldset";
import { UpdatesGroup } from "./updates-group";

/** `settings_ready` is called once per WebView, also under StrictMode. */
let readySent = false;

/** Tests: a fresh WebView. */
export function resetSettingsReady() {
  readySent = false;
}

function command(name: string) {
  invoke(name).catch((error: unknown) => console.error(`${name} failed`, error));
}

/** The id of the notch note under mode D (SPEC-0017 §3.6). */
const D_NOTE_ID = "settings-d-note";

/**
 * The Settings window (SPEC-0013 §3.10, UX §4): display (with the mode C
 * metric and the mode D notch note, SPEC-0017), text size, language,
 * notifications (SPEC-0015), launch at login (SPEC-0016), "Armazenamento"
 * (SPEC-0019 §3.7), "Atualizações" (SPEC-0022 §3.7) and "Sobre" (SPEC-0016).
 * A choice applies at once through the shared save queue
 * (`useSettingsEditor`); the save error line follows the last group that
 * saves through it ("Atualizações").
 */
export function SettingsApp() {
  const t = useT();
  const { shown, degraded, saveFailures, pick } = useSettingsEditor();
  const firstChecked = useRef<HTMLInputElement | null>(null);

  const focusFirst = useCallback(() => {
    firstChecked.current?.focus();
  }, []);

  // Initial focus, then show the window (once per WebView).
  useEffect(() => {
    focusFirst();
    if (!readySent) {
      readySent = true;
      command("settings_ready");
    }
    const onFocus = () => {
      if (document.activeElement === document.body || document.activeElement === null) focusFirst();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [focusFirst]);

  // Cmd-W closes, Cmd-Q quits (no app menu). Esc does nothing.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey) return;
      const key = event.key.toLowerCase();
      if (key === "w") {
        event.preventDefault();
        command("close_settings");
      } else if (key === "q") {
        event.preventDefault();
        command("quit_breathbar");
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  let alert: ReactNode = null;
  if (degraded) alert = t("settings.error.load");
  else if (saveFailures > 0) alert = t("settings.error.save");

  return (
    <main className="settings-scroll">
      <div className="settings-content">
        <Group
          field="displayMode"
          legend={t("settings.display.legend")}
          checked={shown.displayMode}
          disabled={degraded}
          onPick={pick}
          checkedRef={(el) => {
            firstChecked.current = el;
          }}
          options={[
            { value: "a", label: t("settings.display.a") },
            { value: "b", label: t("settings.display.b") },
            {
              value: "c",
              label: t("settings.display.c"),
              // Only while C is the shown mode; the stored metric applies.
              after: shown.displayMode === "c" && (
                <Group
                  nested
                  field="trayMetric"
                  legend={t("settings.display.metric.legend")}
                  checked={shown.trayMetric}
                  disabled={degraded}
                  onPick={pick}
                  options={TRAY_METRICS.map((m) => ({ value: m, label: t(`settings.display.metric.${m}`) }))}
                />
              ),
            },
            {
              value: "d",
              label: t("settings.display.d"),
              describedBy: D_NOTE_ID,
              after: (
                <p id={D_NOTE_ID} className="settings-note">
                  {t("settings.display.dNote")}
                </p>
              ),
            },
          ]}
        />
        <Group
          field="textSize"
          legend={t("settings.textSize.legend")}
          checked={shown.textSize}
          disabled={degraded}
          onPick={pick}
          options={TEXT_SIZES.map((size) => ({ value: size, label: t(`settings.textSize.${size}`) }))}
        />
        <LanguageFieldset checked={shown.language} disabled={degraded} onPick={pick} />
        <NotificationsGroup
          enabled={shown.notificationsEnabled}
          muted={shown.mutedApps}
          disabled={degraded}
          onEnabled={(on) => pick("notificationsEnabled", on)}
        />
        <fieldset className="settings-group" data-field="loginItem">
          <legend className="settings-legend">{t("loginItem.legend")}</legend>
          <LoginItemSwitch />
        </fieldset>
        <StorageFieldset
          scanDownloads={shown.scanDownloads}
          scanNodeModules={shown.scanNodeModules}
          disabled={degraded}
          onToggle={pick}
        />
        <UpdatesGroup
          autoCheck={shown.autoCheckUpdates}
          disabled={degraded}
          onAutoCheck={(on) => pick("autoCheckUpdates", on)}
        />
        {alert !== null && (
          <p key={saveFailures} role="alert" className="settings-alert">
            {alert}
          </p>
        )}
        <AboutSection />
      </div>
    </main>
  );
}
