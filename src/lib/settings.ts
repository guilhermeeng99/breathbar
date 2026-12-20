import { invoke } from "@tauri-apps/api/core";
import { type Locale, pickLocale } from "@/lib/i18n";
import { isTextSize, type TextSize } from "@/lib/text-size";

/** Mirror of Rust's `settings` (SPEC-0013 §3.1). Rust owns them. */
export type LanguagePref = "system" | "pt-BR" | "en";
/** "c" and "d": SPEC-0017. */
export type DisplayMode = "a" | "b" | "c" | "d";
/** The number of mode C (SPEC-0017); kept in every mode. */
export type TrayMetric = "memory" | "cpu" | "disk";
export type Settings = {
  language: LanguagePref;
  textSize: TextSize;
  displayMode: DisplayMode;
  trayMetric: TrayMetric;
  /** SPEC-0019 §3.7: the Downloads opt-in (macOS asks once it is turned on). */
  scanDownloads: boolean;
  /** SPEC-0019 §3.7: the `node_modules` opt-in (FR-40). */
  scanNodeModules: boolean;
};
export type SettingsPatch = Partial<Settings>;
/** `revision` −1 marks a degraded view (the load failed). */
export type SettingsView = { settings: Settings; locale: Locale; revision: number };

export const DEFAULT_SETTINGS: Settings = {
  language: "system",
  textSize: "normal",
  displayMode: "a",
  trayMetric: "memory",
  scanDownloads: false,
  scanNodeModules: false,
};

export const LANGUAGES: readonly LanguagePref[] = ["system", "pt-BR", "en"];
export const DISPLAY_MODES: readonly DisplayMode[] = ["a", "b", "c", "d"];
export const TRAY_METRICS: readonly TrayMetric[] = ["memory", "cpu", "disk"];

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isSettings(value: unknown): value is Settings {
  return (
    isObject(value) &&
    (LANGUAGES as readonly unknown[]).includes(value.language) &&
    isTextSize(value.textSize) &&
    (DISPLAY_MODES as readonly unknown[]).includes(value.displayMode) &&
    (TRAY_METRICS as readonly unknown[]).includes(value.trayMetric) &&
    typeof value.scanDownloads === "boolean" &&
    typeof value.scanNodeModules === "boolean"
  );
}

export function isSettingsView(value: unknown): value is SettingsView {
  return (
    isObject(value) &&
    isSettings(value.settings) &&
    (value.locale === "pt-BR" || value.locale === "en") &&
    typeof value.revision === "number" &&
    Number.isInteger(value.revision)
  );
}

/**
 * `get_settings`, validated. On a rejection or an invalid value it logs and
 * returns the defaults with `pickLocale(fallback)` and `revision: -1`
 * (documented degradation): the panel renders with it, the Settings window
 * does not offer it for editing.
 */
export async function loadSettings(
  fallback: readonly string[] = navigator.languages,
): Promise<SettingsView> {
  try {
    const view = await invoke<unknown>("get_settings");
    if (isSettingsView(view)) return view;
    console.error("get_settings returned an unexpected value", view);
  } catch (error: unknown) {
    console.error("get_settings failed", error);
  }
  return { settings: DEFAULT_SETTINGS, locale: pickLocale(fallback), revision: -1 };
}

/** `set_settings` with only the changed field(s). Rejects with `"save"` or a payload error. */
export async function saveSettings(patch: SettingsPatch): Promise<SettingsView> {
  const view = await invoke<unknown>("set_settings", { patch });
  if (!isSettingsView(view)) throw new Error("set_settings returned an unexpected value");
  return view;
}
