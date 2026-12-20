import { invoke } from "@tauri-apps/api/core";
import { act } from "@testing-library/react";
import { vi } from "vitest";
import { DEFAULT_SETTINGS, type MutedApp, type SettingsView } from "@/lib/settings";
import { useSettingsStore } from "@/stores/settings-store";

/** SPEC-0015 test data: the settings store's muted list and a scripted `set_app_muted`. */
export function seedMuted(mutedApps: MutedApp[], revision = 0) {
  const view: SettingsView = { settings: { ...DEFAULT_SETTINGS, mutedApps }, locale: "en", revision };
  act(() => useSettingsStore.getState().receive(view));
  return view;
}

/** `set_app_muted` answers with `reply(key, muted)`; icons are all null. Returns the calls. */
export function mockMute(reply: (key: string, muted: boolean) => Promise<unknown>) {
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === "get_app_icons") {
      return Object.fromEntries((args as { keys: string[] }).keys.map((k) => [k, null]));
    }
    if (cmd === "set_app_muted") {
      const { key, muted } = args as { key: string; muted: boolean };
      return reply(key, muted);
    }
    return null;
  });
  return () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "set_app_muted");
}
