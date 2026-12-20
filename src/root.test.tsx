import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { PanelApp } from "@/app/panel-app";
import { OnboardingApp } from "@/onboarding-window/onboarding-app";
import { SettingsApp } from "@/settings-window/settings-app";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { pickRoot, Root } from "./root";

afterEach(() => resetSettingsStore());

describe("pickRoot (AC-9)", () => {
  it("maps window labels to apps and throws for others", () => {
    expect(pickRoot("main")).toBe(PanelApp);
    expect(pickRoot("settings")).toBe(SettingsApp);
    expect(pickRoot("onboarding")).toBe(OnboardingApp);
    expect(() => pickRoot("x")).toThrow(/no app for window "x"/);
  });
});

describe("Root (AC-8)", () => {
  it("re-renders in the other language without remounting", () => {
    const { receive } = useSettingsStore.getState();
    receive({
      settings: { language: "pt-BR", textSize: "normal", displayMode: "a", trayMetric: "memory", notificationsEnabled: true, mutedApps: [], onboarded: false, scanDownloads: false, scanNodeModules: false, autoCheckUpdates: true },
      locale: "pt-BR",
      revision: 0,
    });
    render(<Root label="settings" />);
    const legend = screen.getByText("Exibição na barra de menus");
    act(() =>
      receive({
        settings: { language: "en", textSize: "normal", displayMode: "a", trayMetric: "memory", notificationsEnabled: true, mutedApps: [], onboarded: false, scanDownloads: false, scanNodeModules: false, autoCheckUpdates: true },
        locale: "en",
        revision: 1,
      }),
    );
    expect(screen.getByText("Menu bar display")).toBe(legend);
  });
});
