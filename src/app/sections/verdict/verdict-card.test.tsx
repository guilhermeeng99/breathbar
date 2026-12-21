import { invoke } from "@tauri-apps/api/core";
import { act, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import type { PanelSnapshot } from "@/lib/ipc";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import golden from "@/test/fixtures/health-dto.json";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

type Name = keyof typeof fixtures;

beforeEach(() => {
  resetPanelStore();
  captureListeners();
  mockResizeObserver();
  vi.mocked(invoke).mockReset();
  // SPEC-0011's "Quem mais usa" shares the panel and asks for icons.
  vi.mocked(invoke).mockImplementation(async (cmd) => (cmd === "get_app_icons" ? {} : null));
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function show(name: Name, locale: Locale = "pt-BR") {
  const view = renderPanel({ locale });
  act(() => usePanelStore.getState().accept(fixtures[name]));
  return view;
}

const card = (container: HTMLElement) =>
  container.querySelector("section.verdict-card") as HTMLElement | null;

describe("card (AC-10, SPEC-0025 §3.2)", () => {
  it.each([
    ["snapshot-ok", "ok", "Tudo certo"],
    ["snapshot-health-cpu", "strained", "Pesado"],
    ["snapshot-health-memory", "critical", "Crítico"],
  ] as const)("%s: h1 and data-level, VoiceOver only", (name, level, word) => {
    const { container } = show(name);
    const h1 = screen.getByRole("heading", { level: 1 });
    expect(h1).toHaveTextContent(word);
    const section = card(container);
    expect(section).toHaveAttribute("data-level", level);
    expect(screen.getByRole("region", { name: word })).toBe(section);
    // No visible card: the whole section is visually hidden, h1 included.
    expect(section).toHaveClass("sr-only");
    expect(h1.closest(".sr-only")).toBe(section);
    // No shape, no chip, no action button.
    expect(section?.querySelector("svg")).toBeNull();
    expect(section?.querySelector(".bb-chip")).toBeNull();
    expect(section?.querySelector("button")).toBeNull();
  });

  it.each([
    ["pt-BR", "Falta memória: o Mac está usando o disco como memória extra. há 4 min"],
    ["en", "Not enough memory: your Mac is using the disk as extra memory. for 4 min"],
  ] as const)("sentence and duration in %s", (locale, text) => {
    const { container } = show("snapshot-health-memory", locale);
    const p = card(container)?.querySelector("p:not([role])");
    expect(p).toHaveTextContent(text, { normalizeWhitespace: true });
  });

  it("renders the golden DTO", () => {
    const snap = { ...fixtures["snapshot-health-memory"], health: golden } as PanelSnapshot;
    const { container } = renderPanel({ locale: "en" });
    act(() => usePanelStore.getState().accept(snap));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Critical");
    expect(card(container)?.querySelector("p:not([role])")?.textContent).toMatch(/ for \S/);
  });

  it("keeps the polite live region", () => {
    const { container } = show("snapshot-ok");
    const live = card(container)?.querySelector('[role="status"]');
    expect(live).toHaveAttribute("aria-live", "polite");
    expect(live).toHaveAttribute("aria-atomic", "true");
  });

  it("is not rendered while loading", () => {
    const { container } = renderPanel({ locale: "pt-BR" });
    expect(card(container)).toBeNull();
    expect(screen.queryByRole("heading", { level: 2 })).toBeNull();
    expect(screen.getByText("Lendo os dados do seu Mac…")).toBeInTheDocument();
  });
});

describe("live refresh (AC-11)", () => {
  it("a higher seq re-renders the card without a remount", () => {
    const { container } = show("snapshot-health-cpu");
    const section = card(container);
    const next = fixtures["snapshot-health-memory"];
    act(() => usePanelStore.getState().accept({ ...next, seq: 9_999 }));
    expect(card(container)).toBe(section);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Crítico");
    expect(section?.querySelector("p:not([role])")).toHaveTextContent(
      "Falta memória: o Mac está usando o disco como memória extra.",
    );
  });
});

describe("no verdict action (SPEC-0025)", () => {
  it.each(["snapshot-health-disk", "snapshot-health-diskfull", "snapshot-health-memory"] as const)(
    "%s: no button and no focusable element in the verdict slot",
    (fixture) => {
      const { container } = show(fixture);
      const slot = container.querySelector('[data-section="verdict"]') as HTMLElement;
      expect(
        slot.querySelector("button, a[href], input, select, textarea, [tabindex]:not([tabindex='-1'])"),
      ).toBeNull();
    },
  );
});

describe("markup (AC-15)", () => {
  it.each(Object.keys(fixtures) as Name[])("%s: no style attribute in the verdict slot", (name) => {
    const { container } = show(name);
    const el = container.querySelector('[data-section="verdict"]');
    expect(el?.children.length).toBeGreaterThan(0);
    expect(el?.querySelector("[style]")).toBeNull();
  });
});
