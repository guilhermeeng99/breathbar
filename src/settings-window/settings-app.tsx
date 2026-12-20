import { invoke } from "@tauri-apps/api/core";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useT } from "@/lib/i18n-context";
import { type Settings, type SettingsPatch, saveSettings } from "@/lib/settings";
import { TEXT_SIZES } from "@/lib/text-size";
import { selectDegraded, selectSettings, useSettingsStore } from "@/stores/settings-store";

/** `settings_ready` is called once per WebView, also under StrictMode. */
let readySent = false;

/** Tests: a fresh WebView. */
export function resetSettingsReady() {
  readySent = false;
}

function command(name: string) {
  invoke(name).catch((error: unknown) => console.error(`${name} failed`, error));
}

type Field = keyof Settings;

type Option = { value: string; label: string; disabled?: boolean };

type GroupProps = {
  field: Field;
  legend: string;
  options: Option[];
  checked: string;
  disabled: boolean;
  onPick: (field: Field, value: string) => void;
  /** The checked radio of the first group, for initial focus. */
  checkedRef?: (el: HTMLInputElement | null) => void;
};

function Group({ field, legend, options, checked, disabled, onPick, checkedRef }: GroupProps) {
  return (
    <fieldset className="settings-group" data-field={field}>
      <legend className="settings-legend">{legend}</legend>
      {options.map((o) => {
        const isChecked = o.value === checked;
        return (
          <label key={o.value} className="settings-option bb-hit">
            <input
              type="radio"
              name={field}
              value={o.value}
              checked={isChecked}
              disabled={disabled || o.disabled}
              onChange={() => onPick(field, o.value)}
              ref={isChecked ? checkedRef : undefined}
            />
            <span>{o.label}</span>
          </label>
        );
      })}
    </fieldset>
  );
}

/**
 * The Settings window (SPEC-0013 §3.10, UX §4): display, text size, language.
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

  const pick = useCallback((field: Field, value: string) => {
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

  const soon = (key: string) => t("settings.display.soon", { option: t(key) });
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
            { value: "c", label: soon("settings.display.c"), disabled: true },
            { value: "d", label: soon("settings.display.d"), disabled: true },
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
        {alert !== null && (
          <p key={saveFailures} role="alert" className="settings-alert">
            {alert}
          </p>
        )}
      </div>
    </main>
  );
}
