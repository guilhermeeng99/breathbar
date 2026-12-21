import { invoke } from "@tauri-apps/api/core";
import { describe, expect, it, vi } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { flatten } from "./locale-parity";
import {
  DEFAULT_SETTINGS,
  isSettingsView,
  loadSettings,
  saveSettings,
  type SettingsView,
  setAppMuted,
} from "./settings";

const VIEW: SettingsView = {
  settings: {
    language: "en",
    textSize: "large",
    displayMode: "b",
    trayMetric: "cpu",
    notificationsEnabled: true,
    mutedApps: [{ key: "exe:/usr/bin/yes", name: "yes" }],
    onboarded: true,
    scanDownloads: false,
    scanNodeModules: false,
    autoCheckUpdates: true,
  },
  locale: "en",
  revision: 3,
};

describe("loadSettings (AC-6)", () => {
  it("returns a valid view from get_settings", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(VIEW);
    await expect(loadSettings(["fr"])).resolves.toEqual(VIEW);
    expect(invoke).toHaveBeenCalledWith("get_settings");
  });

  it("falls back to degraded defaults when the call is rejected", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValueOnce(new Error("no IPC"));
    await expect(loadSettings(["pt-PT"])).resolves.toEqual({
      settings: DEFAULT_SETTINGS,
      locale: "pt-BR",
      revision: -1,
    });
    expect(error).toHaveBeenCalledOnce();
  });

  it.each([
    ["null", null],
    ["display mode e", { ...VIEW, settings: { ...VIEW.settings, displayMode: "e" } }],
    ["tray metric gpu", { ...VIEW, settings: { ...VIEW.settings, trayMetric: "gpu" } }],
    ["no tray metric", { ...VIEW, settings: { language: "en", textSize: "large", displayMode: "b" } }],
    ["no onboarded (SPEC-0016)", { ...VIEW, settings: { ...VIEW.settings, onboarded: undefined } }],
    ["onboarded not a boolean", { ...VIEW, settings: { ...VIEW.settings, onboarded: "yes" } }],
    ["no revision", { settings: VIEW.settings, locale: "en" }],
    ["unknown locale", { ...VIEW, locale: "fr" }],
    ["unknown text size", { ...VIEW, settings: { ...VIEW.settings, textSize: "huge" } }],
  ])("falls back for %s", async (_name, value) => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockResolvedValueOnce(value);
    const view = await loadSettings(["en-US"]);
    expect(view).toEqual({ settings: DEFAULT_SETTINGS, locale: "en", revision: -1 });
    expect(error).toHaveBeenCalledOnce();
  });
});

describe("saveSettings", () => {
  it("sends only the patch", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(VIEW);
    await expect(saveSettings({ displayMode: "b" })).resolves.toEqual(VIEW);
    expect(invoke).toHaveBeenCalledWith("set_settings", { patch: { displayMode: "b" } });
  });

  it("cannot send onboarded (SPEC-0016 §3.7, compile-time)", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(VIEW);
    // @ts-expect-error `onboarded` is not a PatchKey: only Rust sets it.
    await saveSettings({ onboarded: true });
  });

  it("sends a metric alone (SPEC-0017)", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(VIEW);
    await saveSettings({ trayMetric: "cpu" });
    expect(invoke).toHaveBeenCalledWith("set_settings", { patch: { trayMetric: "cpu" } });
  });

  it("rejects an invalid reply", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({});
    await expect(saveSettings({ textSize: "large" })).rejects.toThrow();
  });
});

describe("isSettingsView", () => {
  it("accepts every valid combination shape", () => {
    expect(isSettingsView({ settings: DEFAULT_SETTINGS, locale: "pt-BR", revision: 0 })).toBe(true);
    expect(isSettingsView({ settings: DEFAULT_SETTINGS, locale: "pt-BR", revision: 0.5 })).toBe(false);
  });

  it("accepts modes C and D and every metric (SPEC-0017 AC-8)", () => {
    for (const displayMode of ["c", "d"] as const) {
      for (const trayMetric of ["memory", "cpu", "disk"] as const) {
        const settings = { ...DEFAULT_SETTINGS, displayMode, trayMetric };
        expect(isSettingsView({ settings, locale: "en", revision: 1 })).toBe(true);
      }
    }
    expect(DEFAULT_SETTINGS.trayMetric).toBe("memory");
  });

  it("requires the two storage opt-ins as booleans, off by default (SPEC-0019 AC-9)", () => {
    expect(DEFAULT_SETTINGS.scanDownloads).toBe(false);
    expect(DEFAULT_SETTINGS.scanNodeModules).toBe(false);
    const on = { ...DEFAULT_SETTINGS, scanDownloads: true, scanNodeModules: true };
    expect(isSettingsView({ settings: on, locale: "en", revision: 1 })).toBe(true);
    const { scanDownloads: _d, ...noDownloads } = DEFAULT_SETTINGS;
    const { scanNodeModules: _n, ...noNodeModules } = DEFAULT_SETTINGS;
    for (const settings of [noDownloads, noNodeModules, { ...DEFAULT_SETTINGS, scanDownloads: "yes" }]) {
      expect(isSettingsView({ settings, locale: "en", revision: 1 })).toBe(false);
    }
  });
});

describe("notifications in the settings (SPEC-0015 AC-10)", () => {
  it("defaults: on, nothing muted", () => {
    expect(DEFAULT_SETTINGS.notificationsEnabled).toBe(true);
    expect(DEFAULT_SETTINGS.mutedApps).toEqual([]);
  });

  it("isSettingsView checks the two fields", () => {
    expect(isSettingsView(VIEW)).toBe(true);
    const bad = [
      { ...VIEW.settings, notificationsEnabled: "yes" },
      { ...VIEW.settings, mutedApps: {} },
      { ...VIEW.settings, mutedApps: [{ name: "yes" }] },
      { ...VIEW.settings, mutedApps: [{ key: "k", name: 3 }] },
      { language: "en", textSize: "large", displayMode: "b", trayMetric: "cpu" },
    ];
    for (const settings of bad) expect(isSettingsView({ ...VIEW, settings })).toBe(false);
  });

  it("mutedApps is not a patch field", () => {
    vi.mocked(invoke).mockResolvedValueOnce(VIEW);
    // @ts-expect-error `mutedApps` changes only through set_app_muted.
    void saveSettings({ mutedApps: [] });
    // The switch is.
    vi.mocked(invoke).mockResolvedValueOnce(VIEW);
    void saveSettings({ notificationsEnabled: false });
    expect(invoke).toHaveBeenLastCalledWith("set_settings", { patch: { notificationsEnabled: false } });
  });

  it("setAppMuted sends only key and muted and validates the reply", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(VIEW);
    await expect(setAppMuted("exe:/usr/bin/yes", true)).resolves.toEqual(VIEW);
    expect(invoke).toHaveBeenCalledWith("set_app_muted", { key: "exe:/usr/bin/yes", muted: true });
    vi.mocked(invoke).mockRejectedValueOnce("full");
    await expect(setAppMuted("k", true)).rejects.toBe("full");
    vi.mocked(invoke).mockResolvedValueOnce({});
    await expect(setAppMuted("k", false)).rejects.toThrow();
  });
});

// Every non-test source file under src/, as text (Vite's glob; no Node types).
const sources = import.meta.glob<string>(["/src/**/*.{ts,tsx}", "!**/*.test.{ts,tsx}"], {
  query: "?raw",
  import: "default",
  eager: true,
});

describe("AC-10", () => {
  it("get_locale and loadLocale are gone", () => {
    expect(Object.keys(sources)).toContain("/src/main.tsx");
    const users = Object.entries(sources)
      .filter(([, text]) => text.includes("get_locale") || text.includes("loadLocale"))
      .map(([path]) => path);
    expect(users).toEqual([]);
  });

  it("both catalogs have the 35 settings.* keys (7 from SPEC-0015, 5 from SPEC-0019, 2 page names from SPEC-0025) and no settings.open or settings.display.soon", () => {
    for (const catalog of [ptBR, en]) {
      const keys = [...flatten(catalog).keys()].filter((k) => k.startsWith("settings."));
      expect(keys).toHaveLength(35);
      expect(keys).not.toContain("settings.open");
      expect(keys).not.toContain("settings.display.soon");
    }
  });

  it("no source uses settings.display.soon (SPEC-0017 AC-8)", () => {
    const users = Object.entries(sources)
      .filter(([, text]) => text.includes("settings.display.soon"))
      .map(([path]) => path);
    expect(users).toEqual([]);
  });
});
