import { act, render, screen } from "@testing-library/react";
import { useEffect } from "react";
import { afterEach, describe, expect, it } from "vitest";
import type { Settings } from "@/lib/settings";
import { resetSettingsStore, selectLocale, useSettingsStore } from "@/stores/settings-store";
import { LocaleProvider, useLocale, useT } from "./i18n-context";

afterEach(() => resetSettingsStore());

let mounts = 0;

function Probe() {
  const t = useT();
  const locale = useLocale();
  useEffect(() => {
    mounts += 1;
  }, []);
  return <p lang={locale}>{t("footer.settings")}</p>;
}

function FromStore() {
  return (
    <LocaleProvider locale={useSettingsStore(selectLocale)}>
      <Probe />
    </LocaleProvider>
  );
}

describe("LocaleProvider fed by the settings store (SPEC-0013 AC-8)", () => {
  it("re-renders useT() users in place when the locale changes", () => {
    mounts = 0;
    const { receive } = useSettingsStore.getState();
    const base: Settings = {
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
    receive({ settings: base, locale: "pt-BR", revision: 0 });
    render(<FromStore />);
    expect(screen.getByText("Ajustes")).toHaveAttribute("lang", "pt-BR");
    act(() => receive({ settings: base, locale: "en", revision: 1 }));
    expect(screen.getByText("Settings")).toHaveAttribute("lang", "en");
    expect(mounts).toBe(1);
  });

  it("useT outside a provider fails loudly", () => {
    function Bare() {
      useT();
      return null;
    }
    expect(() => render(<Bare />)).toThrow(/outside <LocaleProvider>/);
  });
});
