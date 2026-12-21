import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import { DEFAULT_SETTINGS, type Settings } from "@/lib/settings";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { resetSettingsReady, SettingsApp } from "./settings-app";

/** SPEC-0019 AC-9: the "Armazenamento" fieldset of the Settings window. */

function show(locale: Locale, settings: Settings = DEFAULT_SETTINGS) {
  useSettingsStore.getState().receive({ settings, locale, revision: 0 });
  const view = render(
    <LocaleProvider locale={locale}>
      <SettingsApp />
    </LocaleProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: locale === "en" ? "Storage" : "Armazenamento" }));
  return view;
}

const saves = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "set_settings");

beforeEach(() => {
  resetSettingsReady();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation((cmd, args) => {
    if (cmd !== "set_settings") return Promise.resolve();
    const patch = (args as { patch: Partial<Settings> }).patch;
    const settings = { ...useSettingsStore.getState().view.settings, ...patch };
    return Promise.resolve({ settings, locale: "pt-BR", revision: 1 });
  });
});

afterEach(() => resetSettingsStore());

describe("Armazenamento page (AC-9)", () => {
  it.each([
    ["pt-BR", "Armazenamento", "Medir a pasta Downloads", "Procurar pastas node_modules nos projetos", "Arquivos e Pastas"],
    ["en", "Storage", "Measure the Downloads folder", "Look for node_modules folders in projects", "Files and Folders"],
  ] as const)("%s: its own page, two switches off with their notes as subtitles", (locale, legend, downloads, nodeModules, path) => {
    show(locale);
    expect(within(screen.getByRole("main", { name: legend })).getAllByRole("switch")).toHaveLength(2);
    const d = screen.getByRole("switch", { name: downloads });
    const n = screen.getByRole("switch", { name: nodeModules });
    expect(d).not.toBeChecked();
    expect(n).not.toBeChecked();
    expect(d.getAttribute("aria-describedby")).toBeTruthy();
    expect(document.getElementById(d.getAttribute("aria-describedby") ?? "")?.textContent).toContain(path);
    expect(document.getElementById(n.getAttribute("aria-describedby") ?? "")?.textContent).toMatch(/Downloads/);
    expect(document.getElementById(d.getAttribute("aria-describedby") ?? "")).toHaveClass("bb-row-sub");
  });

  it("each switch sends only its own field", async () => {
    show("pt-BR");
    fireEvent.click(screen.getByRole("switch", { name: "Medir a pasta Downloads" }));
    await act(async () => {});
    fireEvent.click(screen.getByRole("switch", { name: "Procurar pastas node_modules nos projetos" }));
    await act(async () => {});
    expect(saves()).toEqual([
      ["set_settings", { patch: { scanDownloads: true } }],
      ["set_settings", { patch: { scanNodeModules: true } }],
    ]);
    expect(screen.getByRole("switch", { name: "Medir a pasta Downloads" })).toBeChecked();
  });

  it("turning Downloads off sends false", async () => {
    show("en", { ...DEFAULT_SETTINGS, scanDownloads: true });
    const box = screen.getByRole("switch", { name: "Measure the Downloads folder" });
    expect(box).toBeChecked();
    fireEvent.click(box);
    await act(async () => {});
    expect(saves()).toEqual([["set_settings", { patch: { scanDownloads: false } }]]);
  });
});

describe("Armazenamento notes stay short (SPEC-0025: little text)", () => {
  // Once kept to one line for the old tall window (SPEC-0019 code review fix);
  // the page now scrolls, but a subtitle should still be one short line.
  it.each([
    ["pt-BR", ptBR.settings.storage],
    ["en", en.settings.storage],
  ] as const)("%s", (_locale, strings) => {
    for (const note of [strings.downloadsNote, strings.nodeModulesNote]) {
      expect(note.length, note).toBeLessThanOrEqual(58);
    }
  });
});
