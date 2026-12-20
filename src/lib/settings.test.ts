import { invoke } from "@tauri-apps/api/core";
import { describe, expect, it, vi } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { flatten } from "./locale-parity";
import { DEFAULT_SETTINGS, isSettingsView, loadSettings, saveSettings, type SettingsView } from "./settings";

const VIEW: SettingsView = {
  settings: { language: "en", textSize: "large", displayMode: "b" },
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
    ["display mode c", { ...VIEW, settings: { ...VIEW.settings, displayMode: "c" } }],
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

  it("both catalogs have the 17 settings.* keys and no settings.open", () => {
    for (const catalog of [ptBR, en]) {
      const keys = [...flatten(catalog).keys()].filter((k) => k.startsWith("settings."));
      expect(keys).toHaveLength(17);
      expect(keys).not.toContain("settings.open");
    }
  });
});
