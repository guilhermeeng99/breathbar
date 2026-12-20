import { useCallback, useRef, useState } from "react";
import { type PatchKey, type Settings, type SettingsPatch, saveSettings } from "@/lib/settings";
import { selectDegraded, selectSettings, useSettingsStore } from "@/stores/settings-store";

export type SettingsEditor = {
  /** The stored settings with the choices still being saved on top. */
  shown: Settings;
  /** The load failed: nothing may be edited. */
  degraded: boolean;
  /** Failures since the last success; also the alert's `key`, so each failure remounts it and VoiceOver announces it again. */
  saveFailures: number;
  /** Saves one field at once (no Save button). */
  pick: (field: PatchKey, value: string | boolean) => void;
};

/**
 * SPEC-0013 §3.10's save queue, shared by the Settings and onboarding windows
 * (SPEC-0016 §3.9): saves are serialised, one `set_settings` in flight at a
 * time, each with only its own field; the choice shows at once and reverts if
 * its save fails.
 */
export function useSettingsEditor(): SettingsEditor {
  const settings = useSettingsStore(selectSettings);
  const degraded = useSettingsStore(selectDegraded);
  const [pending, setPending] = useState<SettingsPatch>({});
  const [saveFailures, setSaveFailures] = useState(0);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const inFlight = useRef(0);

  const pick = useCallback((field: PatchKey, value: string | boolean) => {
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

  return { shown: { ...settings, ...pending }, degraded, saveFailures, pick };
}
