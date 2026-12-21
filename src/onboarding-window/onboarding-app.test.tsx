import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import onboardingCss from "@/styles/onboarding.css?raw";
import { DEFAULT_SETTINGS, type SettingsView } from "@/lib/settings";
import { Root } from "@/root";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { resetOnboardingReady } from "./onboarding-app";

const TEXT = {
  "pt-BR": {
    h1: "Bem-vindo ao Breathbar",
    words: ["Tudo certo", "Pesado", "Crítico"],
    privacy: "Tudo fica no seu Mac. Nada vai para a internet.",
    language: "Idioma",
    switch: "Abrir ao iniciar sessão",
    start: "Começar",
    english: "English",
  },
  en: {
    h1: "Welcome to Breathbar",
    words: ["All good", "Under strain", "Critical"],
    privacy: "Everything stays on your Mac. Nothing goes to the internet.",
    language: "Language",
    switch: "Open at login",
    start: "Get started",
    english: "English",
  },
} as const;

function seed(locale: Locale, revision = 0) {
  useSettingsStore.getState().receive({ settings: DEFAULT_SETTINGS, locale, revision });
}

async function show(locale: Locale = "pt-BR", strict = false) {
  seed(locale);
  const tree = <Root label="onboarding" />;
  render(strict ? <StrictMode>{tree}</StrictMode> : tree);
  await act(async () => {});
}

const calls = (name: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === name);

beforeEach(() => {
  resetOnboardingReady();
  vi.mocked(invoke).mockImplementation((cmd) => Promise.resolve(cmd === "get_login_item" ? "off" : undefined));
});

afterEach(() => {
  resetSettingsStore();
  vi.mocked(invoke).mockImplementation(() => Promise.resolve());
});

describe("OnboardingApp (SPEC-0016 AC-8)", () => {
  it.each(["pt-BR", "en"] as const)("%s: heading, three states by shape and word, privacy, switch off", async (locale) => {
    const text = TEXT[locale];
    await show(locale);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(text.h1);
    const items = within(screen.getByRole("list")).getAllByRole("listitem");
    expect(items).toHaveLength(3);
    expect(items.map((li) => li.querySelector("svg")?.getAttribute("data-shape"))).toEqual(["check", "half", "alert"]);
    expect(items.map((li) => li.querySelector("strong")?.textContent)).toEqual([...text.words]);
    for (const li of items) expect(li.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
    expect(screen.getByText(text.privacy)).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: text.switch })).not.toBeChecked();
    expect(screen.getByRole("radio", { name: locale === "en" ? "System" : "Sistema" })).toBeChecked();
  });

  // SPEC-0025: the states and the settings are cards of rows; the language is
  // a segmented control named by its row title; the states keep a region.
  it.each(["pt-BR", "en"] as const)("%s: cards of rows, a named segmented language control", async (locale) => {
    const text = TEXT[locale];
    await show(locale);
    const list = screen.getByRole("list");
    expect(list).toHaveClass("bb-rows");
    for (const li of within(list).getAllByRole("listitem")) expect(li).toHaveClass("bb-row");
    expect(screen.getByRole("region", { name: locale === "en" ? "The icon" : "O ícone" })).toContainElement(list);
    const group = screen.getByRole("group", { name: text.language });
    expect(group).toHaveClass("bb-segmented");
    expect(within(group).getAllByRole("radio")).toHaveLength(3);
    const card = group.closest(".bb-rows");
    expect(card).toContainElement(screen.getByRole("switch", { name: text.switch }));
  });

  it("choosing English saves only the language and re-renders in English", async () => {
    await show("pt-BR");
    vi.mocked(invoke).mockClear();
    fireEvent.click(screen.getByRole("radio", { name: "English" }));
    await act(async () => {});
    expect(calls("set_settings")).toEqual([["set_settings", { patch: { language: "en" } }]]);
    const view: SettingsView = { settings: { ...DEFAULT_SETTINGS, language: "en" }, locale: "en", revision: 1 };
    act(() => useSettingsStore.getState().receive(view));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(TEXT.en.h1);
    expect(screen.getByRole("button", { name: TEXT.en.start })).toBeInTheDocument();
  });

  it("Começar finishes with the panel, Cmd-W without, Cmd-Q quits, Esc nothing", async () => {
    await show();
    vi.mocked(invoke).mockClear();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(invoke).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Começar" }));
    fireEvent.keyDown(document, { key: "w", metaKey: true });
    fireEvent.keyDown(document, { key: "q", metaKey: true });
    expect(vi.mocked(invoke).mock.calls).toEqual([
      ["finish_onboarding", { showPanel: true }],
      ["finish_onboarding", { showPanel: false }],
      ["quit_breathbar", undefined],
    ]);
  });

  it("the heading has focus before onboarding_ready, sent once under StrictMode", async () => {
    let focusedAtReady: Element | null = null;
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "onboarding_ready") focusedAtReady = document.activeElement;
      return Promise.resolve(cmd === "get_login_item" ? "off" : undefined);
    });
    await show("pt-BR", true);
    expect(calls("onboarding_ready")).toHaveLength(1);
    expect(focusedAtReady).toBe(screen.getByRole("heading", { level: 1 }));
  });

  it("tab order: language radios, switch, Começar", async () => {
    await show();
    const order = [
      ...screen.getAllByRole("radio"),
      screen.getByRole("switch"),
      screen.getByRole("button", { name: "Começar" }),
    ];
    const all = [...document.querySelectorAll("input, button")];
    expect(all).toEqual(order);
  });

  // Regression (owner's Mac check, 2026-12-20): "Get started" was clipped by
  // the window's bottom edge. It now sits in a footer outside the scrolling
  // content, which keeps its own bottom padding (SPEC-0016 §8).
  it.each(["pt-BR", "en"] as const)("%s: the start button is in a footer outside the scrolling content", async (locale) => {
    await show(locale);
    const button = screen.getByRole("button", { name: TEXT[locale].start });
    const main = screen.getByRole("main");
    const footer = button.closest(".onboarding-actions");
    const scroll = main.querySelector(".settings-scroll");
    expect(footer?.parentElement).toBe(main);
    expect(scroll?.parentElement).toBe(main);
    expect(scroll).not.toContainElement(button);
    expect(scroll).toContainElement(screen.getByRole("heading", { level: 1 }));
  });

  it("the footer never shrinks, has no rule, and the content scrolls above it", () => {
    const rule = (selector: string) => {
      const start = onboardingCss.indexOf(`${selector} {`);
      return start < 0 ? "" : onboardingCss.slice(start, onboardingCss.indexOf("}", start));
    };
    expect(rule(".onboarding-window")).toMatch(/flex-direction: column/);
    expect(rule(".onboarding-window > .settings-scroll")).toMatch(/min-height: 0/);
    expect(rule(".onboarding-actions")).toMatch(/flex: none/);
    expect(rule(".onboarding-actions")).toMatch(/padding: \S+ \S+ 1(\.\d+)?rem/);
    expect(rule(".onboarding-actions")).not.toMatch(/border/);
  });
});
