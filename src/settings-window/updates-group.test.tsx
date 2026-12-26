import { invoke } from "@tauri-apps/api/core";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import { DEFAULT_SETTINGS, type Settings } from "@/lib/settings";
import { type UpdateStatus, WHYS } from "@/lib/update";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { resetUpdateStore } from "@/stores/update-store";
import { resetSettingsReady, SettingsApp } from "./settings-app";

const system = vi.hoisted(() => ({ os: "macos" }));
vi.mock("@/lib/os", async (original) => ({
  ...(await original<typeof import("@/lib/os")>()),
  get OS() {
    return system.os;
  },
}));

/** SPEC-0022 AC-7 (page order) and AC-10 (the "Atualizações" page). */

let reply: UpdateStatus;

function show(locale: Locale = "pt-BR", settings: Settings = DEFAULT_SETTINGS) {
  useSettingsStore.getState().receive({ settings, locale, revision: 0 });
  const view = render(
    <LocaleProvider locale={locale}>
      <SettingsApp />
    </LocaleProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: locale === "en" ? "Updates" : "Atualizações" }));
  return view;
}

/** The "Atualizações" page, opened from the sidebar (SPEC-0025 §3.3). */
const group = (title: string) => within(screen.getByRole("main", { name: title }));
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd);

beforeEach(() => {
  resetSettingsReady();
  reply = { state: "idle", last: null };
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === "get_update_status") return { ...reply, seq: 0 };
    if (cmd === "get_login_item") return "off";
    if (cmd === "get_app_info") return { version: "1.0.0" };
    if (cmd !== "set_settings") return undefined;
    const patch = (args as { patch: Partial<Settings> }).patch;
    return { settings: { ...useSettingsStore.getState().view.settings, ...patch }, locale: "pt-BR", revision: 1 };
  });
});

afterEach(() => {
  system.os = "macos";
  resetSettingsStore();
  resetUpdateStore();
});

/** Renders and waits for the status read. */
async function shown(status: UpdateStatus, locale: Locale = "pt-BR") {
  reply = status;
  show(locale);
  await act(async () => {});
}

describe("Atualizações page", () => {
  it.each([
    ["pt-BR", "Armazenamento", "Atualizações", "Sobre"],
    ["en", "Storage", "Updates", "About"],
  ] as const)("%s: right before About, after Storage", async (locale, storage, updates, about) => {
    await shown({ state: "idle", last: null }, locale);
    const pages = within(screen.getByRole("navigation")).getAllByRole("button").map((b) => b.textContent);
    expect(pages.slice(-3)).toEqual([storage, updates, about]);
  });

  it("the switch is on by default and saves only autoCheckUpdates", async () => {
    await shown({ state: "idle", last: null });
    const box = group("Atualizações").getByRole("switch", { name: "Procurar e baixar automaticamente" });
    expect(box).toBeChecked();
    expect(document.getElementById(box.getAttribute("aria-describedby") ?? "")?.textContent).toMatch(/GitHub/);
    fireEvent.click(box);
    await act(async () => {});
    expect(calls("set_settings")).toEqual([["set_settings", { patch: { autoCheckUpdates: false } }]]);
    expect(box).not.toBeChecked();
  });

  it("Procurar agora sends check_for_updates when idle", async () => {
    await shown({ state: "idle", last: "upToDate" });
    const g = group("Atualizações");
    expect(g.getByRole("status")).toHaveTextContent("Você está na versão mais recente.");
    fireEvent.click(g.getByRole("button", { name: "Procurar agora" }));
    await act(async () => {});
    expect(calls("check_for_updates")).toHaveLength(1);
  });

  it.each<[UpdateStatus, string]>([
    [{ state: "checking" }, "Procurando…"],
    [{ state: "downloading", version: "1.0.1" }, "Baixando a versão 1.0.1…"],
    [{ state: "installing", version: "1.0.1" }, "Atualizando…"],
    [{ state: "unavailable", why: "devBuild" }, "Atualizações desligadas nesta versão de desenvolvimento."],
  ])("busy or unavailable: Procurar agora disabled (%j)", async (status, text) => {
    await shown(status);
    const g = group("Atualizações");
    expect(g.getByRole("button", { name: "Procurar agora" })).toBeDisabled();
    expect(g.getByRole("status")).toHaveTextContent(text);
  });

  it("failed: the retry line", async () => {
    await shown({ state: "idle", last: "failed" });
    expect(group("Atualizações").getByRole("status")).toHaveTextContent(
      "Não consegui verificar agora. Vou tentar de novo mais tarde.",
    );
  });

  it("failed with automatic checks off: no promise to try again", async () => {
    reply = { state: "idle", last: "failed" };
    show("en", { ...DEFAULT_SETTINGS, autoCheckUpdates: false });
    await act(async () => {});
    expect(group("Updates").getByRole("status").textContent).toBe("Couldn't check right now.");
  });

  it("ready: the footer's restart button and, after a failed install, the alert", async () => {
    await shown({ state: "ready", version: "1.0.1", installError: true });
    const g = group("Atualizações");
    expect(g.getByRole("status")).toHaveTextContent("Versão 1.0.1 pronta.");
    expect(g.getByRole("alert")).toHaveTextContent("Não consegui instalar a atualização.");
    fireEvent.click(g.getByRole("button", { name: "Reiniciar para atualizar" }));
    await act(async () => {});
    expect(calls("apply_update")).toHaveLength(1);
  });

  it.each(["pt-BR", "en"] as const)("%s: every Why renders a defined, non-empty status line", async (locale) => {
    const error = vi.spyOn(console, "error");
    for (const why of WHYS) {
      resetUpdateStore();
      await shown({ state: "unavailable", why }, locale);
      const g = group(locale === "en" ? "Updates" : "Atualizações");
      const text = g.getByRole("status").textContent ?? "";
      expect(text.trim().length, why).toBeGreaterThan(0);
      expect(text, why).not.toMatch(/update\./);
      cleanup();
    }
    expect(error.mock.calls.filter(([m]) => String(m).startsWith("i18n"))).toEqual([]);
    error.mockRestore();
  });
});

/** SPEC-0035 AC-6. */
describe.each(["windows", "linux"])("the page on %s", (os) => {
  it.each([
    ["pt-BR", "Atualizações", "Esta é uma prévia e não se atualiza sozinha."],
    ["en", "Updates", "This is a preview and it doesn't update itself."],
  ] as const)("%s: only the text about previews", async (locale, title, text) => {
    system.os = os;
    await shown({ state: "unavailable", why: "notBundled" }, locale);
    const g = group(title);
    expect(g.getByRole("status")).toHaveTextContent(text);
    expect(g.queryByRole("switch")).toBeNull();
    expect(g.queryByRole("button")).toBeNull();
    expect(g.queryByRole("alert")).toBeNull();
    const field = document.querySelector('[data-field="updates"]');
    expect(field?.textContent).toBe(g.getByRole("status").textContent);
  });
});

it("macOS keeps the switch and the button, also when unavailable", async () => {
  await shown({ state: "unavailable", why: "notBundled" }, "en");
  const g = group("Updates");
  expect(g.getByRole("switch", { name: "Check and download automatically" })).toBeInTheDocument();
  expect(g.getByRole("button", { name: "Check now" })).toBeDisabled();
});
