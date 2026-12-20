import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import type { Settings, SettingsView } from "@/lib/settings";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { resetSettingsReady, SettingsApp } from "./settings-app";

const BASE: Settings = { language: "system", textSize: "normal", displayMode: "a", trayMetric: "memory", notificationsEnabled: true, mutedApps: [], onboarded: false, scanDownloads: false, scanNodeModules: false, autoCheckUpdates: true };

function seed(revision = 0, settings: Settings = BASE, locale: Locale = "pt-BR") {
  useSettingsStore.getState().receive({ settings, locale, revision });
}

function show(locale: Locale = "pt-BR", strict = false) {
  const tree = (
    <LocaleProvider locale={locale}>
      <SettingsApp />
    </LocaleProvider>
  );
  return render(strict ? <StrictMode>{tree}</StrictMode> : tree);
}

const calls = (name: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === name);

/** A controllable `set_settings`: each call waits until resolved by the test. */
function deferSaves() {
  const pending: { resolve: (v: SettingsView) => void; reject: (e: unknown) => void }[] = [];
  vi.mocked(invoke).mockImplementation((cmd) => {
    if (cmd !== "set_settings") return Promise.resolve();
    return new Promise((resolve, reject) => pending.push({ resolve, reject }));
  });
  return pending;
}

const radio = (name: string) => screen.getByRole("radio", { name });

beforeEach(() => {
  resetSettingsReady();
  seed();
});

afterEach(() => resetSettingsStore());

describe("SettingsApp (AC-7)", () => {
  it.each([
    [
      "pt-BR",
      ["Exibição na barra de menus", "Tamanho do texto", "Idioma", "Notificações", "Início de sessão", "Armazenamento", "Atualizações", "Sobre"],
      ["Só o ícone", "Ícone e uma palavra quando algo pesa", "Ícone e um número", "Texto compacto"],
      ["Normal", "Grande", "Muito grande"],
      ["Sistema", "Português (Brasil)", "English"],
    ],
    [
      "en",
      ["Menu bar display", "Text size", "Language", "Notifications", "Login", "Storage", "Updates", "About"],
      ["Icon only", "Icon, plus a word when something is heavy", "Icon and a number", "Compact text"],
      ["Normal", "Large", "Extra large"],
      ["System", "Português (Brasil)", "English"],
    ],
  ] as const)("%s: groups in UX order (notifications, login, storage, updates, About after language), C and D enabled", (locale, legends, display, sizes, languages) => {
    show(locale);
    const groups = screen.getAllByRole("group");
    expect(groups.map((g) => g.querySelector("legend")?.textContent)).toEqual(legends);
    const labels = (i: number) => within(groups[i] as HTMLElement).getAllByRole("radio").map((r) => r.closest("label")?.textContent);
    expect(labels(0)).toEqual(display);
    expect(labels(1)).toEqual(sizes);
    expect(labels(2)).toEqual(languages);
    for (const label of display) expect(radio(label)).toBeEnabled();
    expect(document.body.textContent).not.toMatch(/em breve|coming soon/);
    expect(radio(display[0])).toBeChecked();
  });

  it("choosing B sends only that field and checks B at once", async () => {
    const saves = deferSaves();
    show();
    fireEvent.click(radio("Ícone e uma palavra quando algo pesa"));
    expect(radio("Ícone e uma palavra quando algo pesa")).toBeChecked();
    await act(async () => {});
    expect(calls("set_settings")).toEqual([["set_settings", { patch: { displayMode: "b" } }]]);
    await act(async () => saves[0]?.resolve({ settings: { ...BASE, displayMode: "b" }, locale: "pt-BR", revision: 1 }));
    expect(radio("Ícone e uma palavra quando algo pesa")).toBeChecked();
    expect(useSettingsStore.getState().view.revision).toBe(1);
  });

  it("the login group holds the switch; About shows the version (SPEC-0016 AC-9)", async () => {
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "get_login_item") return Promise.resolve("on");
      if (cmd === "get_app_info") return Promise.resolve({ version: "1.2.3" });
      return Promise.resolve();
    });
    show();
    await act(async () => {});
    const login = screen.getByRole("group", { name: "Início de sessão" });
    expect(within(login).getByRole("switch", { name: "Abrir ao iniciar sessão" })).toBeChecked();
    expect(within(screen.getByRole("group", { name: "Sobre" })).getByText("Versão 1.2.3")).toBeInTheDocument();
  });

  it("B then Grande: two calls, the second only after the first resolves", async () => {
    const saves = deferSaves();
    show();
    fireEvent.click(radio("Ícone e uma palavra quando algo pesa"));
    fireEvent.click(radio("Grande"));
    await act(async () => {});
    expect(calls("set_settings")).toHaveLength(1);
    expect(radio("Grande")).toBeChecked();
    await act(async () => saves[0]?.resolve({ settings: { ...BASE, displayMode: "b" }, locale: "pt-BR", revision: 1 }));
    expect(calls("set_settings")).toEqual([
      ["set_settings", { patch: { displayMode: "b" } }],
      ["set_settings", { patch: { textSize: "large" } }],
    ]);
    await act(async () =>
      saves[1]?.resolve({ settings: { ...BASE, displayMode: "b", textSize: "large" }, locale: "pt-BR", revision: 2 }),
    );
    expect(radio("Ícone e uma palavra quando algo pesa")).toBeChecked();
    expect(radio("Grande")).toBeChecked();
  });

  it("a rejected save checks A again and shows the alert", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const saves = deferSaves();
    show();
    fireEvent.click(radio("Ícone e uma palavra quando algo pesa"));
    await act(async () => {});
    await act(async () => saves[0]?.reject("save"));
    expect(radio("Só o ícone")).toBeChecked();
    expect(screen.getByRole("alert")).toHaveTextContent("Não consegui salvar essa mudança. Tente de novo.");
    expect(error).toHaveBeenCalled();
    // The next successful change clears it.
    fireEvent.click(radio("Grande"));
    await act(async () => {});
    await act(async () => saves[1]?.resolve({ settings: { ...BASE, textSize: "large" }, locale: "pt-BR", revision: 1 }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("a second failure in a row remounts the alert so it is announced again (AC-24)", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const saves = deferSaves();
    show();
    fireEvent.click(radio("Ícone e uma palavra quando algo pesa"));
    await act(async () => {});
    await act(async () => saves[0]?.reject("save"));
    const first = screen.getByRole("alert");
    fireEvent.click(radio("Grande"));
    await act(async () => {});
    await act(async () => saves[1]?.reject("save"));
    expect(radio("Normal")).toBeChecked();
    const second = screen.getByRole("alert");
    expect(second).toHaveTextContent("Não consegui salvar essa mudança. Tente de novo.");
    expect(second).not.toBe(first);
    expect(first.isConnected).toBe(false);
  });

  it("a degraded view disables every radio and says so", () => {
    resetSettingsStore();
    seed(-1, BASE, "en");
    show("en");
    for (const r of screen.getAllByRole("radio")) expect(r).toBeDisabled();
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Couldn't read your settings. Close this window and open it again.",
    );
    act(() => seed(0, BASE, "en"));
    expect(radio("Icon only")).toBeEnabled();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("focuses the checked display radio before settings_ready", () => {
    let focusedAtReady: Element | null = null;
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "settings_ready") focusedAtReady = document.activeElement;
      return Promise.resolve();
    });
    seed(1, { ...BASE, displayMode: "b" });
    show();
    expect(focusedAtReady).toBe(radio("Ícone e uma palavra quando algo pesa"));
  });

  it("Cmd-W closes, Cmd-Q quits, Esc does nothing", () => {
    show();
    vi.mocked(invoke).mockClear();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(invoke).not.toHaveBeenCalled();
    fireEvent.keyDown(document, { key: "w", metaKey: true });
    fireEvent.keyDown(document, { key: "q", metaKey: true });
    expect(vi.mocked(invoke).mock.calls).toEqual([["close_settings"], ["quit_breathbar"]]);
  });

  it("calls settings_ready exactly once under StrictMode", () => {
    show("pt-BR", true);
    expect(calls("settings_ready")).toHaveLength(1);
  });

  it("a window focus with nothing focused lands on the display radio", () => {
    show();
    (document.activeElement as HTMLElement | null)?.blur();
    fireEvent.focus(window);
    expect(document.activeElement).toBe(radio("Só o ícone"));
  });
});

describe("SettingsApp, modes C and D (SPEC-0017 AC-8)", () => {
  const METRICS = {
    "pt-BR": { c: "Ícone e um número", d: "Texto compacto", legend: "Número mostrado", metrics: ["Memória (pressão)", "Processador", "Espaço livre no disco"] },
    en: { c: "Icon and a number", d: "Compact text", legend: "Number shown", metrics: ["Memory (pressure)", "Processor", "Free disk space"] },
  } as const;

  it.each(["pt-BR", "en"] as const)("%s: the metric group exists only while C is shown", async (locale) => {
    const m = METRICS[locale];
    const saves = deferSaves();
    show(locale);
    expect(screen.queryByRole("group", { name: m.legend })).toBeNull();
    fireEvent.click(radio(m.c));
    const group = screen.getByRole("group", { name: m.legend });
    const metrics = within(group).getAllByRole("radio");
    expect(metrics.map((r) => r.closest("label")?.textContent)).toEqual([...m.metrics]);
    expect(metrics[0]).toBeChecked();
    await act(async () => {});
    expect(calls("set_settings")).toEqual([["set_settings", { patch: { displayMode: "c" } }]]);
    await act(async () => saves[0]?.resolve({ settings: { ...BASE, displayMode: "c" }, locale, revision: 1 }));
    fireEvent.click(radio(m.d));
    expect(screen.queryByRole("group", { name: m.legend })).toBeNull();
  });

  it("a metric sends only trayMetric and keeps C", async () => {
    const saves = deferSaves();
    seed(1, { ...BASE, displayMode: "c" });
    show();
    fireEvent.click(radio("Espaço livre no disco"));
    expect(radio("Espaço livre no disco")).toBeChecked();
    await act(async () => {});
    expect(calls("set_settings")).toEqual([["set_settings", { patch: { trayMetric: "disk" } }]]);
    await act(async () =>
      saves[0]?.resolve({ settings: { ...BASE, displayMode: "c", trayMetric: "disk" }, locale: "pt-BR", revision: 2 }),
    );
    expect(radio("Ícone e um número")).toBeChecked();
    expect(radio("Espaço livre no disco")).toBeChecked();
  });

  it("the stored metric shows when C is chosen again", () => {
    seed(1, { ...BASE, displayMode: "a", trayMetric: "cpu" });
    show("en");
    fireEvent.click(radio("Icon and a number"));
    expect(radio("Processor")).toBeChecked();
  });

  it.each([
    ["pt-BR", "Texto compacto", "Em MacBooks com notch"],
    ["en", "Compact text", "On MacBooks with a notch"],
  ] as const)("%s: the D radio is described by the notch note", (locale, d, start) => {
    show(locale);
    const input = radio(d);
    const id = input.getAttribute("aria-describedby");
    expect(id).toBeTruthy();
    const note = document.getElementById(id ?? "");
    expect(note?.textContent?.startsWith(start)).toBe(true);
    expect(note?.textContent).toMatch(/Finder/);
    expect(input).toHaveAccessibleDescription(note?.textContent ?? "");
  });
});
