import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { PanelApp } from "@/app/panel-app";
import { SettingsApp } from "@/settings-window/settings-app";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { pickRoot, Root } from "./root";

afterEach(() => resetSettingsStore());

describe("pickRoot (AC-9)", () => {
  it("maps window labels to apps and throws for others", () => {
    expect(pickRoot("main")).toBe(PanelApp);
    expect(pickRoot("settings")).toBe(SettingsApp);
    // The first-launch onboarding window was removed (owner decision 2026-12-21).
    expect(() => pickRoot("onboarding")).toThrow(/no app for window "onboarding"/);
    expect(() => pickRoot("x")).toThrow(/no app for window "x"/);
  });
});

describe("Root (AC-8)", () => {
  it("re-renders in the other language without remounting", () => {
    const { receive } = useSettingsStore.getState();
    receive({
      settings: { language: "pt-BR", textSize: "normal", displayMode: "a", trayMetric: "memory", notificationsEnabled: true, mutedApps: [], scanDownloads: false, scanNodeModules: false, autoCheckUpdates: true },
      locale: "pt-BR",
      revision: 0,
    });
    render(<Root label="settings" />);
    const title = screen.getByRole("heading", { level: 1, name: "Geral" });
    act(() =>
      receive({
        settings: { language: "en", textSize: "normal", displayMode: "a", trayMetric: "memory", notificationsEnabled: true, mutedApps: [], scanDownloads: false, scanNodeModules: false, autoCheckUpdates: true },
        locale: "en",
        revision: 1,
      }),
    );
    expect(screen.getByRole("heading", { level: 1, name: "General" })).toBe(title);
  });
});
