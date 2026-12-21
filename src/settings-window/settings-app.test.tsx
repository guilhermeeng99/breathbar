import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import type { Settings, SettingsView } from "@/lib/settings";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { resetSettingsReady, SettingsApp, setFirstSettingsPage } from "./settings-app";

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
/** Opens a page from the sidebar. */
const go = (page: string) => fireEvent.click(screen.getByRole("button", { name: page }));
const navItems = () => within(screen.getByRole("navigation")).getAllByRole("button");

beforeEach(() => {
  resetSettingsReady();
  seed();
});

afterEach(() => resetSettingsStore());

describe("SettingsApp sidebar and pages (SPEC-0025 AC-4)", () => {
  it.each([
    ["pt-BR", ["Geral", "Barra de menus", "Notificações", "Armazenamento", "Atualizações", "Sobre"]],
    ["en", ["General", "Menu bar", "Notifications", "Storage", "Updates", "About"]],
  ] as const)("%s: six pages in order; opens on General", (locale, pages) => {
    show(locale);
    expect(navItems().map((b) => b.textContent)).toEqual([...pages]);
    expect(navItems()[0]).toHaveAttribute("aria-current", "page");
    expect(navItems().filter((b) => b.hasAttribute("aria-current"))).toHaveLength(1);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(pages[0]);
    expect(screen.getByRole("main", { name: pages[0] })).toBeInTheDocument();
    for (const b of navItems()) expect(b.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
  });

  it("the sidebar shows the app name and version", async () => {
    vi.mocked(invoke).mockImplementation((cmd) =>
      Promise.resolve(cmd === "get_app_info" ? { version: "1.2.3" } : undefined),
    );
    show();
    await act(async () => {});
    const nav = screen.getByRole("navigation", { name: "Ajustes do Breathbar" });
    expect(within(nav).getByText("Breathbar")).toBeInTheDocument();
    expect(within(nav).getByText("Versão 1.2.3")).toBeInTheDocument();
  });

  it("each control is on exactly one page, and only the selected page is rendered", async () => {
    vi.mocked(invoke).mockImplementation((cmd) => Promise.resolve(cmd === "get_login_item" ? "off" : undefined));
    show("en");
    await act(async () => {});
    const general = screen.getByRole("main");
    expect(within(general).getByRole("group", { name: "Text size" })).toBeInTheDocument();
    expect(within(general).getByRole("group", { name: "Language" })).toBeInTheDocument();
    expect(within(general).getByRole("switch", { name: "Open at login" })).toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: "Icon only" })).toBeNull();

    go("Menu bar");
    expect(screen.getByRole("group", { name: "Display" })).toBeInTheDocument();
    expect(radio("Icon only")).toBeChecked();
    expect(screen.queryByRole("group", { name: "Text size" })).toBeNull();

    go("Notifications");
    expect(screen.getByRole("switch", { name: "Notify me when something needs attention" })).toBeChecked();
    expect(screen.getByRole("region", { name: "Muted apps" })).toHaveTextContent("No muted apps.");

    go("Storage");
    expect(screen.getAllByRole("switch")).toHaveLength(2);

    go("Updates");
    expect(screen.getByRole("switch", { name: "Check and download automatically" })).toBeChecked();
    expect(screen.getByRole("button", { name: "Check now" })).toBeInTheDocument();

    go("About");
    expect(screen.getByRole("button", { name: "Source on GitHub" })).toBeInTheDocument();
    expect(screen.queryByRole("switch")).toBeNull();
  });

  it("Up and Down move the selection and focus through the sidebar", () => {
    show("en");
    const [general, menuBar] = navItems();
    expect(document.activeElement).toBe(general);
    fireEvent.keyDown(general as HTMLElement, { key: "ArrowUp" });
    expect(document.activeElement).toBe(general);
    fireEvent.keyDown(general as HTMLElement, { key: "ArrowDown" });
    expect(document.activeElement).toBe(menuBar);
    expect(menuBar).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Menu bar");
    const about = navItems().at(-1) as HTMLElement;
    about.focus();
    fireEvent.keyDown(about, { key: "ArrowDown" });
    expect(document.activeElement).toBe(about);
    expect(about).toHaveAttribute("aria-current", "page");
    fireEvent.keyDown(about, { key: "ArrowUp" });
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Updates");
  });

  it("setFirstSettingsPage opens on that page (dev preview)", () => {
    setFirstSettingsPage("storage");
    show("en");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Storage");
    expect(document.activeElement).toHaveTextContent("Storage");
  });
});

describe("SettingsApp (AC-7)", () => {
  it.each([
    ["pt-BR", ["Só o ícone", "Ícone e uma palavra quando algo pesa", "Ícone e um número", "Texto compacto"], ["Normal", "Grande", "Muito grande"], ["Sistema", "Português (Brasil)", "English"]],
    ["en", ["Icon only", "Icon, plus a word when something is heavy", "Icon and a number", "Compact text"], ["Normal", "Large", "Extra large"], ["System", "Português (Brasil)", "English"]],
  ] as const)("%s: text size and language are segmented; the display modes are radio rows, C and D enabled", (locale, display, sizes, languages) => {
    show(locale);
    const labels = (name: string) =>
      within(screen.getByRole("group", { name })).getAllByRole("radio").map((r) => r.closest("label")?.textContent);
    expect(labels(locale === "en" ? "Text size" : "Tamanho do texto")).toEqual(sizes);
    expect(labels(locale === "en" ? "Language" : "Idioma")).toEqual(languages);
    expect(screen.getByRole("group", { name: locale === "en" ? "Language" : "Idioma" })).toHaveClass("bb-segmented");
    go(locale === "en" ? "Menu bar" : "Barra de menus");
    expect(labels(locale === "en" ? "Display" : "Exibição")).toEqual(display);
    for (const label of display) expect(radio(label)).toBeEnabled();
    expect(document.body.textContent).not.toMatch(/em breve|coming soon/);
    expect(radio(display[0])).toBeChecked();
  });

  it("only the chosen display row shows the check", () => {
    seed(1, { ...BASE, displayMode: "b" });
    show();
    go("Barra de menus");
    const rows = [...document.querySelectorAll(".settings-choice")];
    expect(rows.map((r) => r.querySelector(".settings-choice-check") !== null)).toEqual([false, true, false, false]);
    for (const r of rows) expect(r.querySelector("svg")?.getAttribute("aria-hidden") ?? "true").toBe("true");
  });

  it("choosing B sends only that field and checks B at once", async () => {
    const saves = deferSaves();
    show();
    go("Barra de menus");
    fireEvent.click(radio("Ícone e uma palavra quando algo pesa"));
    expect(radio("Ícone e uma palavra quando algo pesa")).toBeChecked();
    await act(async () => {});
    expect(calls("set_settings")).toEqual([["set_settings", { patch: { displayMode: "b" } }]]);
    await act(async () => saves[0]?.resolve({ settings: { ...BASE, displayMode: "b" }, locale: "pt-BR", revision: 1 }));
    expect(radio("Ícone e uma palavra quando algo pesa")).toBeChecked();
    expect(useSettingsStore.getState().view.revision).toBe(1);
  });

  it("General holds the login switch; About shows the version (SPEC-0016 AC-9)", async () => {
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "get_login_item") return Promise.resolve("on");
      if (cmd === "get_app_info") return Promise.resolve({ version: "1.2.3" });
      return Promise.resolve();
    });
    show();
    await act(async () => {});
    expect(within(screen.getByRole("main")).getByRole("switch", { name: "Abrir ao iniciar sessão" })).toBeChecked();
    go("Sobre");
    await act(async () => {});
    expect(within(screen.getByRole("main")).getByText("Versão 1.2.3")).toBeInTheDocument();
  });

  it("Grande then English: two calls, the second only after the first resolves", async () => {
    const saves = deferSaves();
    show();
    fireEvent.click(radio("Grande"));
    fireEvent.click(radio("English"));
    await act(async () => {});
    expect(calls("set_settings")).toHaveLength(1);
    expect(radio("English")).toBeChecked();
    await act(async () => saves[0]?.resolve({ settings: { ...BASE, textSize: "large" }, locale: "pt-BR", revision: 1 }));
    expect(calls("set_settings")).toEqual([
      ["set_settings", { patch: { textSize: "large" } }],
      ["set_settings", { patch: { language: "en" } }],
    ]);
    await act(async () =>
      saves[1]?.resolve({ settings: { ...BASE, textSize: "large", language: "en" }, locale: "pt-BR", revision: 2 }),
    );
    expect(radio("Grande")).toBeChecked();
    expect(radio("English")).toBeChecked();
  });

  it("a rejected save checks Normal again and shows the alert at the top of the page", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const saves = deferSaves();
    show();
    fireEvent.click(radio("Grande"));
    await act(async () => {});
    await act(async () => saves[0]?.reject("save"));
    expect(radio("Normal")).toBeChecked();
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("Não consegui salvar essa mudança. Tente de novo.");
    expect(screen.getByRole("main").firstElementChild).toBe(alert);
    expect(error).toHaveBeenCalled();
    // The next successful change clears it.
    fireEvent.click(radio("Muito grande"));
    await act(async () => {});
    await act(async () => saves[1]?.resolve({ settings: { ...BASE, textSize: "xlarge" }, locale: "pt-BR", revision: 1 }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("a second failure in a row remounts the alert so it is announced again (AC-24)", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const saves = deferSaves();
    show();
    fireEvent.click(radio("Grande"));
    await act(async () => {});
    await act(async () => saves[0]?.reject("save"));
    const first = screen.getByRole("alert");
    fireEvent.click(radio("Muito grande"));
    await act(async () => {});
    await act(async () => saves[1]?.reject("save"));
    expect(radio("Normal")).toBeChecked();
    const second = screen.getByRole("alert");
    expect(second).toHaveTextContent("Não consegui salvar essa mudança. Tente de novo.");
    expect(second).not.toBe(first);
    expect(first.isConnected).toBe(false);
  });

  it("a degraded view disables every control and says so", () => {
    resetSettingsStore();
    seed(-1, BASE, "en");
    show("en");
    for (const r of screen.getAllByRole("radio")) expect(r).toBeDisabled();
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Couldn't read your settings. Close this window and open it again.",
    );
    go("Menu bar");
    for (const r of screen.getAllByRole("radio")) expect(r).toBeDisabled();
    go("Storage");
    for (const r of screen.getAllByRole("switch")) expect(r).toBeDisabled();
    act(() => seed(0, BASE, "en"));
    go("Menu bar");
    expect(radio("Icon only")).toBeEnabled();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("focuses the selected sidebar item before settings_ready", () => {
    let focusedAtReady: Element | null = null;
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "settings_ready") focusedAtReady = document.activeElement;
      return Promise.resolve();
    });
    show();
    expect(focusedAtReady).toBe(screen.getByRole("button", { name: "Geral" }));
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

  it("a window focus with nothing focused lands on the selected sidebar item", () => {
    show();
    go("Armazenamento");
    (document.activeElement as HTMLElement | null)?.blur();
    fireEvent.focus(window);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Armazenamento" }));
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
    go(locale === "en" ? "Menu bar" : "Barra de menus");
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
    go("Barra de menus");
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
    go("Menu bar");
    fireEvent.click(radio("Icon and a number"));
    expect(radio("Processor")).toBeChecked();
  });

  it.each([
    ["pt-BR", "Texto compacto", "Em MacBooks com notch"],
    ["en", "Compact text", "On MacBooks with a notch"],
  ] as const)("%s: the D radio is described by the notch note, its subtitle", (locale, d, start) => {
    show(locale);
    go(locale === "en" ? "Menu bar" : "Barra de menus");
    const input = radio(d);
    const id = input.getAttribute("aria-describedby");
    expect(id).toBeTruthy();
    const note = document.getElementById(id ?? "");
    expect(note?.textContent?.startsWith(start)).toBe(true);
    expect(note?.textContent).toMatch(/Finder/);
    expect(input).toHaveAccessibleDescription(note?.textContent ?? "");
    expect(note).toHaveClass("bb-row-sub");
  });
});
