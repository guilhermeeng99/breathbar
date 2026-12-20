import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen } from "@testing-library/react";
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

describe("card (AC-10)", () => {
  it.each([
    ["snapshot-ok", "ok", "Tudo certo", "check"],
    ["snapshot-health-cpu", "strained", "Pesado", "half"],
    ["snapshot-health-memory", "critical", "Crítico", "alert"],
  ] as const)("%s: h1, data-level and shape", (name, level, word, shape) => {
    const { container } = show(name);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(word);
    const section = card(container);
    expect(section).toHaveAttribute("data-level", level);
    expect(section?.querySelector(".verdict-head svg")).toHaveAttribute("data-shape", shape);
    expect(screen.getByRole("region", { name: word })).toBe(section);
  });

  it.each([
    ["pt-BR", "Falta memória: o Mac está usando o disco como memória extra.", "há 4 min"],
    ["en", "Not enough memory: your Mac is using the disk as extra memory.", "for 4 min"],
  ] as const)("sentence and duration in %s", (locale, sentence, since) => {
    const { container } = show("snapshot-health-memory", locale);
    const p = container.querySelector(".verdict-sentence");
    expect(p).toHaveTextContent(`${sentence} ${since}`);
    const time = p?.querySelector("time");
    expect(time).toHaveTextContent(since);
    expect(time).toHaveAttribute("datetime", "PT240S");
  });

  it("renders the golden DTO", () => {
    const snap = { ...fixtures["snapshot-health-memory"], health: golden } as PanelSnapshot;
    const { container } = renderPanel({ locale: "en" });
    act(() => usePanelStore.getState().accept(snap));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Critical");
    expect(container.querySelectorAll(".why-list > li")).toHaveLength(3);
  });

  it("is not rendered while loading", () => {
    const { container } = renderPanel({ locale: "pt-BR" });
    expect(card(container)).toBeNull();
    expect(screen.queryByRole("heading", { level: 2 })).toBeNull();
    expect(screen.getByText("Lendo os dados do seu Mac…")).toBeInTheDocument();
  });
});

describe("live refresh (AC-11)", () => {
  it("a higher seq re-renders the card and list without a remount", () => {
    const { container } = show("snapshot-health-cpu");
    const section = card(container);
    const next = fixtures["snapshot-health-memory"];
    act(() => usePanelStore.getState().accept({ ...next, seq: 9_999 }));
    expect(card(container)).toBe(section);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Crítico");
    expect(screen.getAllByRole("listitem")[0]).toHaveTextContent(
      "Pouca memória: Google Chrome (6,1 GB) e Docker (4,0 GB) usam mais",
    );
  });
});

describe("storage suggestion (AC-12)", () => {
  const name = "Ver o que ocupa o disco";

  it.each([
    "snapshot-ok",
    "snapshot-health-memory",
    "snapshot-health-cpu",
    "snapshot-health-hot",
    "snapshot-health-long",
  ] as const)("absent for %s", (fixture) => {
    show(fixture);
    expect(screen.queryByRole("button", { name })).toBeNull();
  });

  it.each(["snapshot-health-disk", "snapshot-health-diskfull"] as const)(
    "shown for %s as the primary Button",
    (fixture) => {
      show(fixture);
      const button = screen.getByRole("button", { name });
      expect(button).toHaveAttribute("type", "button");
      expect(button).toHaveClass("bb-button", "bb-button--primary", "bb-hit");
    },
  );

  it("one command per second, also for a double click", () => {
    vi.useFakeTimers();
    show("snapshot-health-disk");
    vi.mocked(invoke).mockClear();
    const button = screen.getByRole("button", { name });
    fireEvent.click(button);
    fireEvent.click(button);
    expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_system_settings")).toEqual([
      ["open_system_settings", { pane: "storage" }],
    ]);
  });

  it("a rejection logs, shows the failure line and throws nothing", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    show("snapshot-health-disk");
    vi.mocked(invoke).mockRejectedValueOnce("notOpened");
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name }));
    });
    // The footer's update feed (SPEC-0022) logs the mock's empty reply too.
    expect(error.mock.calls.filter(([m]) => !String(m).startsWith("get_update_status"))).toHaveLength(1);
    const status = screen
      .getAllByRole("status")
      .find((el) => el.textContent === "Não consegui abrir os Ajustes do Sistema.");
    expect(status).toBeDefined();
    expect(card(document.body)?.contains(status ?? null)).toBe(true);
  });

  it("keyboard: the button is the first focusable element and focus-visible", () => {
    vi.useFakeTimers();
    const { container } = show("snapshot-health-disk");
    vi.mocked(invoke).mockClear();
    const scroll = container.querySelector("main.panel-scroll") as HTMLElement;
    const focusable = scroll.querySelectorAll<HTMLElement>(
      "button, a[href], input, select, textarea, [tabindex]:not([tabindex='-1'])",
    );
    const button = screen.getByRole("button", { name });
    expect(focusable[0]).toBe(button);
    // No user-event in this repo: keyboard focus, then the native button's
    // Enter and Space activation (a click), 1 s apart.
    fireEvent.keyDown(scroll, { key: "Tab" });
    button.focus();
    expect(document.activeElement).toBe(button);
    expect(button.matches(":focus-visible")).toBe(true);
    fireEvent.keyDown(button, { key: "Enter" });
    fireEvent.click(button);
    vi.advanceTimersByTime(1_000);
    fireEvent.keyUp(button, { key: " " });
    fireEvent.click(button);
    expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_system_settings")).toHaveLength(2);
  });
});

describe("markup (AC-15)", () => {
  it.each(Object.keys(fixtures) as Name[])("%s: no style attribute in the verdict and why slots", (name) => {
    const { container } = show(name);
    for (const slot of ["verdict", "why"]) {
      const el = container.querySelector(`[data-section="${slot}"]`);
      expect(el?.children.length).toBeGreaterThan(0);
      expect(el?.querySelector("[style]")).toBeNull();
    }
  });
});
