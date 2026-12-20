import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen } from "@testing-library/react";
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
  return render(
    <LocaleProvider locale={locale}>
      <SettingsApp />
    </LocaleProvider>,
  );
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

describe("Armazenamento fieldset (AC-9)", () => {
  it.each([
    ["pt-BR", "Armazenamento", "Medir a pasta Downloads", "Procurar pastas node_modules nos projetos", "Arquivos e Pastas"],
    ["en", "Storage", "Measure the Downloads folder", "Look for node_modules folders in projects", "Files and Folders"],
  ] as const)("%s: after login, before Sobre, two unchecked boxes with their notes", (locale, legend, downloads, nodeModules, path) => {
    show(locale);
    // SPEC-0019 §3.7: "Armazenamento" after "Início de sessão", before "Sobre".
    const legends = screen.getAllByRole("group").map((g) => g.querySelector("legend")?.textContent);
    const at = legends.indexOf(legend);
    expect(legends[at - 1]).toBe(locale === "en" ? "Login" : "Início de sessão");
    expect(legends.at(-1)).toBe(locale === "en" ? "About" : "Sobre");
    const d = screen.getByRole("checkbox", { name: downloads });
    const n = screen.getByRole("checkbox", { name: nodeModules });
    expect(d).not.toBeChecked();
    expect(n).not.toBeChecked();
    expect(d.getAttribute("aria-describedby")).toBeTruthy();
    expect(document.getElementById(d.getAttribute("aria-describedby") ?? "")?.textContent).toContain(path);
    expect(document.getElementById(n.getAttribute("aria-describedby") ?? "")?.textContent).toMatch(/Downloads/);
  });

  it("each checkbox sends only its own field", async () => {
    show("pt-BR");
    fireEvent.click(screen.getByRole("checkbox", { name: "Medir a pasta Downloads" }));
    await act(async () => {});
    fireEvent.click(screen.getByRole("checkbox", { name: "Procurar pastas node_modules nos projetos" }));
    await act(async () => {});
    expect(saves()).toEqual([
      ["set_settings", { patch: { scanDownloads: true } }],
      ["set_settings", { patch: { scanNodeModules: true } }],
    ]);
    expect(screen.getByRole("checkbox", { name: "Medir a pasta Downloads" })).toBeChecked();
  });

  it("turning Downloads off sends false", async () => {
    show("en", { ...DEFAULT_SETTINGS, scanDownloads: true });
    const box = screen.getByRole("checkbox", { name: "Measure the Downloads folder" });
    expect(box).toBeChecked();
    fireEvent.click(box);
    await act(async () => {});
    expect(saves()).toEqual([["set_settings", { patch: { scanDownloads: false } }]]);
  });
});

describe("Armazenamento notes fit one line (SPEC-0013 AC-15 at Normal)", () => {
  // Measured in the browser preview at 440 pt: 64 characters wrap, 57 do not.
  // Two-line notes pushed the default height past a 1440x900 screen with the
  // Dock (SPEC-0019 code review fix), so `height_for` assumes one line each.
  it.each([
    ["pt-BR", ptBR.settings.storage],
    ["en", en.settings.storage],
  ] as const)("%s", (_locale, strings) => {
    for (const note of [strings.downloadsNote, strings.nodeModulesNote]) {
      expect(note.length, note).toBeLessThanOrEqual(58);
    }
  });
});
