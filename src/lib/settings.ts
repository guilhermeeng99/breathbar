import { invoke } from "@tauri-apps/api/core";
import { type Locale, pickLocale } from "@/lib/i18n";
import { isTextSize, type TextSize } from "@/lib/text-size";

/** Mirror of Rust's `settings` (SPEC-0013 §3.1). Rust owns them. */
export type LanguagePref = "system" | "pt-BR" | "en";
/** "c" and "d": SPEC-0017. */
export type DisplayMode = "a" | "b" | "c" | "d";
/** The number of mode C (SPEC-0017); kept in every mode. */
export type TrayMetric = "memory" | "cpu" | "disk";
/** An app the user asked not to be notified about (SPEC-0015 §3.7). */
export type MutedApp = { key: string; name: string };
export type Settings = {
  language: LanguagePref;
  textSize: TextSize;
  displayMode: DisplayMode;
  trayMetric: TrayMetric;
  notificationsEnabled: boolean;
  mutedApps: MutedApp[];
  /** The onboarding was seen (SPEC-0016). Read-only: set by Rust when it closes. */
  onboarded: boolean;
  /** SPEC-0019 §3.7: the Downloads opt-in (macOS asks once it is turned on). */
  scanDownloads: boolean;
  /** SPEC-0019 §3.7: the `node_modules` opt-in (FR-40). */
  scanNodeModules: boolean;
  /** SPEC-0022 §3.6: check for and download updates automatically (FR-65). */
  autoCheckUpdates: boolean;
};
/**
 * Mirrors Rust's strict `SettingsPatch` fields (SPEC-0015 §3.7): `mutedApps`
 * changes only through `set_app_muted`, and `onboarded` is never patched
 * (SPEC-0016: set by Rust when the onboarding closes). Later specs extend
 * this one list.
 */
export type PatchKey =
  | "language"
  | "textSize"
  | "displayMode"
  | "trayMetric"
  | "notificationsEnabled"
  | "scanDownloads"
  | "scanNodeModules"
  | "autoCheckUpdates";
export type SettingsPatch = Partial<Pick<Settings, PatchKey>>;
/** `revision` −1 marks a degraded view (the load failed). */
export type SettingsView = { settings: Settings; locale: Locale; revision: number };

export const DEFAULT_SETTINGS: Settings = {
  language: "system",
  textSize: "normal",
  displayMode: "a",
  trayMetric: "memory",
  notificationsEnabled: true,
  mutedApps: [],
  onboarded: false,
  scanDownloads: false,
  scanNodeModules: false,
  autoCheckUpdates: true,
};

export const LANGUAGES: readonly LanguagePref[] = ["system", "pt-BR", "en"];
export const DISPLAY_MODES: readonly DisplayMode[] = ["a", "b", "c", "d"];
export const TRAY_METRICS: readonly TrayMetric[] = ["memory", "cpu", "disk"];

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isMutedApp(value: unknown): value is MutedApp {
  return isObject(value) && typeof value.key === "string" && typeof value.name === "string";
}

function isSettings(value: unknown): value is Settings {
  return (
    isObject(value) &&
    (LANGUAGES as readonly unknown[]).includes(value.language) &&
    isTextSize(value.textSize) &&
    (DISPLAY_MODES as readonly unknown[]).includes(value.displayMode) &&
    (TRAY_METRICS as readonly unknown[]).includes(value.trayMetric) &&
    typeof value.notificationsEnabled === "boolean" &&
    Array.isArray(value.mutedApps) &&
    value.mutedApps.every(isMutedApp) &&
    typeof value.onboarded === "boolean" &&
    typeof value.scanDownloads === "boolean" &&
    typeof value.scanNodeModules === "boolean" &&
    typeof value.autoCheckUpdates === "boolean"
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

/**
 * `set_app_muted` (SPEC-0015 §3.7): Rust resolves the name from its own
 * snapshot. Rejects with the `MuteError` string (`"unknown"`, `"full"`,
 * `"save"`) or an `Error` for an invalid reply.
 */
export async function setAppMuted(key: string, muted: boolean): Promise<SettingsView> {
  const view = await invoke<unknown>("set_app_muted", { key, muted });
  if (!isSettingsView(view)) throw new Error("set_app_muted returned an unexpected value");
  return view;
}
