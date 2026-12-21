import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import { DEFAULT_SETTINGS, type Settings, type SettingsView } from "@/lib/settings";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { resetSettingsReady, SettingsApp } from "./settings-app";

/** SPEC-0015 AC-10: the "Notificações" group of the Settings window. */
const MUTED: Settings = {
  ...DEFAULT_SETTINGS,
  mutedApps: [
    { key: "bundle:/Applications/Docker.app", name: "Docker" },
    { key: "exe:/usr/bin/yes", name: "yes" },
  ],
};

function seed(settings: Settings = MUTED, revision = 0, locale: Locale = "pt-BR") {
  useSettingsStore.getState().receive({ settings, locale, revision });
}

function show(locale: Locale = "pt-BR") {
  const view = render(
    <LocaleProvider locale={locale}>
      <SettingsApp />
    </LocaleProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: locale === "en" ? "Notifications" : "Notificações" }));
  return view;
}

/** The "Notificações" page, opened from the sidebar (SPEC-0025 §3.3). */
const group = () => screen.getByRole("main", { name: /^(Notificações|Notifications)$/ });
const calls = (name: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === name);

beforeEach(() => {
  resetSettingsReady();
  vi.mocked(invoke).mockResolvedValue(undefined);
});

afterEach(() => resetSettingsStore());

describe("NotificationsGroup (SPEC-0015 AC-10)", () => {
  it.each([
    [
      "pt-BR",
      "Notificações",
      "Avisar quando algo precisar de atenção",
      "Até 3 por dia. O macOS também controla isso em Ajustes do Sistema › Notificações.",
      "Apps silenciados",
      "Voltar a avisar sobre Docker",
      "Voltar a avisar",
    ],
    [
      "en",
      "Notifications",
      "Notify me when something needs attention",
      "Up to 3 a day. macOS also controls this in System Settings › Notifications.",
      "Muted apps",
      "Notify again about Docker",
      "Notify again",
    ],
  ] as const)("%s: the page with its switch row and the muted apps group", (locale, legend, label, hint, muted, aria, button) => {
    seed(MUTED, 0, locale);
    show(locale);
    const g = group();
    expect(within(g).getByRole("heading", { level: 1 })).toHaveTextContent(legend);
    expect(within(g).getByRole("region", { name: muted })).toBeInTheDocument();
    const box = within(g).getByRole("switch", { name: label });
    expect(box).toBeChecked();
    expect(box).toHaveAccessibleDescription(hint);
    expect(within(g).getByRole("list", { name: muted })).toBeInTheDocument();
    const unmute = within(g).getByRole("button", { name: aria });
    expect(unmute).toHaveTextContent(button);
    expect(within(g).getAllByRole("listitem").map((li) => li.firstChild?.textContent)).toEqual(["Docker", "yes"]);
    for (const li of within(g).getAllByRole("listitem")) expect(li).toHaveClass("bb-row");
  });

  it("toggling sends only notificationsEnabled", async () => {
    seed();
    show();
    const box = within(group()).getByRole("switch");
    vi.mocked(invoke).mockImplementation(async (cmd) =>
      cmd === "set_settings" ? ({ settings: { ...MUTED, notificationsEnabled: false }, locale: "pt-BR", revision: 1 } satisfies SettingsView) : undefined,
    );
    fireEvent.click(box);
    expect(box).not.toBeChecked();
    await vi.waitFor(() => expect(calls("set_settings")).toHaveLength(1));
    expect(calls("set_settings")[0]).toEqual(["set_settings", { patch: { notificationsEnabled: false } }]);
    await vi.waitFor(() => expect(useSettingsStore.getState().view.revision).toBe(1));
  });

  it("Voltar a avisar calls set_app_muted with muted false and receives the reply", async () => {
    seed();
    show();
    const after: SettingsView = { settings: { ...MUTED, mutedApps: [MUTED.mutedApps[1]!] }, locale: "pt-BR", revision: 1 };
    vi.mocked(invoke).mockImplementation(async (cmd) => (cmd === "set_app_muted" ? after : undefined));
    fireEvent.click(screen.getByRole("button", { name: "Voltar a avisar sobre Docker" }));
    expect(calls("set_app_muted")).toEqual([["set_app_muted", { key: "bundle:/Applications/Docker.app", muted: false }]]);
    await vi.waitFor(() => expect(screen.queryByText("Docker")).toBeNull());
    expect(screen.getByText("yes")).toBeInTheDocument();
  });

  it("an empty list says so", () => {
    seed(DEFAULT_SETTINGS);
    show("en");
    expect(within(group()).getByText("No muted apps.")).toBeInTheDocument();
    expect(within(group()).queryByRole("list")).toBeNull();
  });

  it("a degraded view disables the group", () => {
    seed(MUTED, -1);
    show();
    const g = group();
    expect(within(g).getByRole("switch")).toBeDisabled();
    for (const b of within(g).getAllByRole("button")) expect(b).toBeDisabled();
  });

  it("a rejected unmute keeps the row and shows the error line", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    seed();
    show();
    vi.mocked(invoke).mockImplementation(async (cmd) => {
      if (cmd === "set_app_muted") throw "save";
      return undefined;
    });
    fireEvent.click(screen.getByRole("button", { name: "Voltar a avisar sobre Docker" }));
    const alert = await within(group()).findByRole("alert");
    expect(alert).toHaveTextContent("Não consegui salvar essa mudança. Tente de novo.");
    expect(screen.getByText("Docker")).toBeInTheDocument();
    await act(async () => {});
  });

  it("the list stays usable when notifications are off", () => {
    seed({ ...MUTED, notificationsEnabled: false });
    show();
    expect(within(group()).getByRole("switch")).not.toBeChecked();
    expect(screen.getByRole("button", { name: "Voltar a avisar sobre Docker" })).toBeEnabled();
  });
});
