import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import type { PanelSnapshot } from "@/lib/ipc";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let seq = 500;

beforeEach(() => {
  resetPanelStore();
  captureListeners();
  mockResizeObserver();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (cmd) => (cmd === "get_app_icons" ? {} : null));
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function show(snap: PanelSnapshot, locale: Locale = "en") {
  const view = renderPanel({ locale });
  act(() => usePanelStore.getState().accept({ ...snap, seq: ++seq }));
  return view;
}

const region = (locale: Locale = "en") =>
  screen.getByRole("region", { name: locale === "en" ? "Storage" : "Armazenamento" });
const list = () => document.querySelector("#storage-category-list") as HTMLElement;
const items = () => [...list().querySelectorAll(":scope > li")];
const ready = fixtures["snapshot-scan-ready"];

describe("category list (AC-6, SPEC-0025 §3.2)", () => {
  it.each([
    ["pt-BR", "Armazenamento", "pelo menos 12 GB", "Mostrar no Finder", "Outros", "cerca de 204 GB"],
    ["en", "Storage", "at least 12 GB", "Show in Finder", "Others", "about 204 GB"],
  ] as const)("%s: 5 rows like the app cards, then Others", (locale, title, atLeast, reveal, others, othersValue) => {
    show(ready, locale);
    const r = region(locale);
    // Named by the card's h2, like Memória and Processador; no inner heading.
    expect(list()).toHaveAttribute("aria-labelledby", "storage-title");
    expect(list()).toHaveAttribute("role", "list");
    expect(within(r).getByRole("list", { name: title })).toBe(list());
    expect(within(r).queryByRole("heading", { level: 3 })).toBeNull();
    expect(list()).toHaveClass("apps-list");
    // The 5 largest with a size; Time Machine's count-only row goes into Others.
    expect(items()).toHaveLength(6);
    for (const row of items()) expect(row).toHaveClass("apps-row");
    expect(items()[0]?.querySelector(".apps-value")).toHaveTextContent("30 GB");
    // Visible "≥ 12 GB"; VoiceOver hears "pelo menos 12 GB" / "at least 12 GB".
    const value = items()[2]?.querySelector(".apps-value");
    expect(value?.querySelector("[aria-hidden='true']")).toHaveTextContent("≥ 12 GB");
    expect(value?.querySelector(".sr-only")).toHaveTextContent(atLeast);
    // One thin bar per category, relative to the largest.
    const meters = within(list()).getAllByRole("meter");
    expect(meters).toHaveLength(5);
    expect(meters[0]).toHaveAttribute("aria-valuenow", "30000000000");
    expect(meters[0]).toHaveAttribute("aria-valuemax", "30000000000");
    expect(meters[2]?.getAttribute("aria-valuetext")).toContain(locale === "en" ? "at least" : "pelo menos");
    // No toggle: no "Show all", no collapsed state.
    expect(within(r).queryByRole("button", { name: /show all|mostrar todas/i })).toBeNull();
    // Others: muted aggregate, used − rows, approximate, described for VoiceOver.
    const last = items()[5] as HTMLElement;
    expect(last).toHaveClass("apps-row--others");
    expect(last).toHaveTextContent(`${others}${othersValue}`);
    expect(last).toHaveAccessibleDescription(/macOS/);
    // Docker is not revealable; 4 icon buttons in the chevron column.
    expect(within(items()[3] as HTMLElement).queryByRole("button")).toBeNull();
    const buttons = within(list()).getAllByRole("button");
    expect(buttons).toHaveLength(4);
    expect(buttons[0]).toHaveAccessibleName(`${reveal}: Downloads`);
    expect(buttons[0]).toHaveTextContent("");
    expect(buttons[0]).toHaveAttribute("title", reveal);
    expect(buttons[0]).toHaveClass("bb-button--icon", "storage-reveal");
    expect(r.querySelector("a[href]")).toBeNull();
  });

  it("0 rows: only Others, the whole used amount", () => {
    const storage = ready.storage!;
    const result = storage.scan.result!;
    const none = { ...ready, storage: { ...storage, scan: { ...storage.scan, result: { ...result, categories: [] } } } };
    show(none);
    expect(items()).toHaveLength(1);
    expect(items()[0]).toHaveTextContent("Othersabout 284 GB");
  });
});

describe("reveal button (AC-8)", () => {
  const reveals = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "reveal_in_finder");

  it("one command per click burst, with the category id only", () => {
    vi.useFakeTimers();
    show(ready);
    const button = within(list()).getByRole("button", { name: "Show in Finder: Downloads" });
    fireEvent.click(button);
    fireEvent.click(button);
    expect(reveals()).toEqual([["reveal_in_finder", { category: "downloads" }]]);
    act(() => vi.advanceTimersByTime(1_000));
    fireEvent.click(button);
    expect(reveals()).toHaveLength(2);
  });

  it("a rejection logs and fills SPEC-0012's status line", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockImplementation(async (cmd) => {
      if (cmd === "reveal_in_finder") throw "notScanned";
      return cmd === "get_app_icons" ? {} : null;
    });
    show(ready, "pt-BR");
    fireEvent.click(within(list()).getByRole("button", { name: "Mostrar no Finder: Downloads" }));
    const status = region("pt-BR").querySelector(":scope > .storage-status");
    await vi.waitFor(() =>
      expect(status).toHaveTextContent("Não consegui mostrar Downloads no Finder. Verifique de novo."),
    );
    expect(error).toHaveBeenCalled();
  });
});
