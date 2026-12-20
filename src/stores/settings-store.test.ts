import { afterEach, describe, expect, it, vi } from "vitest";
import type { SettingsView } from "@/lib/settings";
import { captureListeners } from "@/test/render-panel";
import {
  applyDocumentPrefs,
  followDocumentPrefs,
  listenSettingsChanged,
  resetSettingsStore,
  selectDegraded,
  selectLocale,
  useSettingsStore,
} from "./settings-store";

const view = (revision: number, over: Partial<SettingsView["settings"]> = {}, locale: SettingsView["locale"] = "pt-BR"): SettingsView => ({
  settings: { language: "system", textSize: "normal", displayMode: "a", trayMetric: "memory", notificationsEnabled: true, mutedApps: [], onboarded: false, scanDownloads: false, scanNodeModules: false, autoCheckUpdates: true, ...over },
  locale,
  revision,
});

afterEach(() => resetSettingsStore());

describe("settings store (AC-8)", () => {
  it("drops a lower revision", () => {
    const { receive } = useSettingsStore.getState();
    receive(view(2, { displayMode: "b" }));
    receive(view(1));
    expect(useSettingsStore.getState().view.settings.displayMode).toBe("b");
  });

  it("replaces a degraded view with any real one", () => {
    const { receive } = useSettingsStore.getState();
    receive(view(-1, {}, "en"));
    expect(selectDegraded(useSettingsStore.getState())).toBe(true);
    receive(view(0));
    expect(selectDegraded(useSettingsStore.getState())).toBe(false);
    expect(selectLocale(useSettingsStore.getState())).toBe("pt-BR");
  });

  it("settings:changed updates the store, <html lang> and the text size", async () => {
    const root = document.documentElement;
    const events = captureListeners();
    applyDocumentPrefs(view(0), "settings");
    expect(root.dataset.window).toBe("settings");
    const stop = followDocumentPrefs();
    await listenSettingsChanged();
    events.emit("settings:changed", view(1, { textSize: "xlarge", language: "en" }, "en"));
    expect(useSettingsStore.getState().view.revision).toBe(1);
    expect(root.lang).toBe("en");
    expect(root.dataset.textSize).toBe("xlarge");
    stop();
  });

  it("an invalid settings:changed is logged and dropped", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const events = captureListeners();
    useSettingsStore.getState().receive(view(0));
    await listenSettingsChanged();
    events.emit("settings:changed", { settings: { displayMode: "c" }, revision: 9 });
    expect(useSettingsStore.getState().view.revision).toBe(0);
    expect(error).toHaveBeenCalledOnce();
  });
});
