import { invoke } from "@tauri-apps/api/core";
import { Fragment, type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useT } from "@/lib/i18n-context";
import { type PatchKey, type Settings, type SettingsPatch, saveSettings, TRAY_METRICS } from "@/lib/settings";
import { TEXT_SIZES } from "@/lib/text-size";
import { selectDegraded, selectSettings, useSettingsStore } from "@/stores/settings-store";
import { NotificationsGroup } from "./notifications-group";
import { StorageFieldset } from "./storage-fieldset";

/** `settings_ready` is called once per WebView, also under StrictMode. */
let readySent = false;

/** Tests: a fresh WebView. */
export function resetSettingsReady() {
  readySent = false;
}

function command(name: string) {
  invoke(name).catch((error: unknown) => console.error(`${name} failed`, error));
}

/** What a choice changes: one `set_settings` field. */
type Field = PatchKey;

type Option = {
  value: string;
  label: string;
  /** `aria-describedby` of the radio. */
  describedBy?: string;
  /** Shown right after the option (nested group, note). */
  after?: ReactNode;
};

/** The id of the notch note under mode D (SPEC-0017 §3.6). */
const D_NOTE_ID = "settings-d-note";

type GroupProps = {
  field: Field;
  legend: string;
  options: Option[];
  checked: string;
  disabled: boolean;
  onPick: (field: Field, value: string | boolean) => void;
  /** The checked radio of the first group, for initial focus. */
  checkedRef?: (el: HTMLInputElement | null) => void;
  /** A group nested inside another option (the mode C metric). */
  nested?: boolean;
};

function Group({ field, legend, options, checked, disabled, onPick, checkedRef, nested }: GroupProps) {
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

/**
 * The Settings window (SPEC-0013 §3.10, UX §4): display (with the mode C
 * metric and the mode D notch note, SPEC-0017), text size, language,
 * notifications (SPEC-0015) and "Armazenamento" (SPEC-0019 §3.7; before
 * "Sobre" once that exists).
 * A choice applies at once (no Save button); saves are serialised, one
 * `set_settings` in flight at a time, each with only its own field.
 */
export function SettingsApp() {
  const t = useT();
  const settings = useSettingsStore(selectSettings);
  const degraded = useSettingsStore(selectDegraded);
  const [pending, setPending] = useState<SettingsPatch>({});
  /** Failures since the last success; also the alert's `key`, so each failure remounts it and VoiceOver announces it again. */
  const [saveFailures, setSaveFailures] = useState(0);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const inFlight = useRef(0);
  const firstChecked = useRef<HTMLInputElement | null>(null);

  const pick = useCallback((field: Field, value: string | boolean) => {
    const patch = { [field]: value } as SettingsPatch;
    setPending((p) => ({ ...p, ...patch }));
    inFlight.current += 1;
    queue.current = queue.current
      .then(() => saveSettings(patch))
      .then(
        (view) => {
          useSettingsStore.getState().receive(view);
          setSaveFailures(0);
        },
        (error: unknown) => {
          console.error("set_settings failed", error);
          setPending((p) => {
            const { [field]: _dropped, ...rest } = p;
            return rest;
          });
          setSaveFailures((n) => n + 1);
        },
      )
      .finally(() => {
        inFlight.current -= 1;
        if (inFlight.current === 0) setPending({});
      });
  }, []);

  const shown: Settings = { ...settings, ...pending };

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
        <Group
          field="language"
          legend={t("settings.language.legend")}
          checked={shown.language}
          disabled={degraded}
          onPick={pick}
          options={[
            { value: "system", label: t("settings.language.system") },
            { value: "pt-BR", label: t("settings.language.ptBR") },
            { value: "en", label: t("settings.language.en") },
          ]}
        />
        <NotificationsGroup
          enabled={shown.notificationsEnabled}
          muted={shown.mutedApps}
          disabled={degraded}
          onEnabled={(on) => pick("notificationsEnabled", on)}
        />
        <StorageFieldset
          scanDownloads={shown.scanDownloads}
          scanNodeModules={shown.scanNodeModules}
          disabled={degraded}
          onToggle={pick}
        />
        {alert !== null && (
          <p key={saveFailures} role="alert" className="settings-alert">
            {alert}
          </p>
        )}
      </div>
    </main>
  );
}
