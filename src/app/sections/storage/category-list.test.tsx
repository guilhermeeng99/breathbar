import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import type { PanelSnapshot } from "@/lib/ipc";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let events: ReturnType<typeof captureListeners>;
let seq = 500;

beforeEach(() => {
  resetPanelStore();
  events = captureListeners();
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

describe("category list (AC-6)", () => {
  it.each([
    ["pt-BR", "O que mais ocupa espaço", "Mostrar todas (8)", "Mostrar menos", "pelo menos 12 GB", "3 cópias", "Mostrar no Finder", "Downloads"],
    ["en", "What takes up the most space", "Show all (8)", "Show fewer", "at least 12 GB", "3 copies", "Show in Finder", "Downloads"],
  ] as const)("%s: heading, 3 rows, show all, sizes, buttons", (locale, heading, showAll, fewer, atLeast, copies, reveal, name) => {
    show(ready, locale);
    const r = region(locale);
    expect(within(r).getByRole("heading", { level: 3 })).toHaveTextContent(heading);
    expect(list()).toHaveAttribute("aria-labelledby", "storage-categories");
    // WebKit needs the explicit role on a `list-style: none` list (AC-15).
    expect(list()).toHaveAttribute("role", "list");
    expect(within(r).getByRole("list", { name: heading })).toBe(list());
    expect(list()).not.toHaveAttribute("aria-expanded");
    expect(items()).toHaveLength(3);
    const toggle = within(r).getByRole("button", { name: showAll });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(toggle).toHaveAttribute("aria-controls", "storage-category-list");
    expect(items()[0]?.querySelector(".cat-size")).toHaveTextContent("30 GB");
    expect(items()[2]?.querySelector(".cat-size")).toHaveTextContent(atLeast);
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    expect(toggle).toHaveTextContent(fewer);
    expect(items()).toHaveLength(8);
    const last = items()[7] as HTMLElement;
    expect(last.querySelector(".cat-size")).toHaveTextContent(copies);
    expect(within(last).queryByRole("button")).toBeNull();
    // Docker, iPhone backups and node_modules are not revealable.
    expect(within(items()[3] as HTMLElement).queryByRole("button")).toBeNull();
    const buttons = within(list()).getAllByRole("button");
    expect(buttons).toHaveLength(4);
    expect(buttons[0]).toHaveAccessibleName(`${reveal}: ${name}`);
    expect(buttons[0]?.textContent?.startsWith(reveal)).toBe(true);
    expect(r.querySelector("a[href]")).toBeNull();
  });

  it("collapsed again after the viewEpoch remount", async () => {
    show(ready);
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    fireEvent.click(within(region()).getByRole("button", { name: "Show all (8)" }));
    expect(items()).toHaveLength(8);
    events.emit("panel:hidden", null);
    expect(items()).toHaveLength(3);
    expect(within(region()).getByRole("button", { name: "Show all (8)" })).toHaveAttribute("aria-expanded", "false");
  });

  it("no toggle for 3 rows or fewer; nothingBig for 0 rows", () => {
    const storage = ready.storage!;
    const result = storage.scan.result!;
    const few = { ...ready, storage: { ...storage, scan: { ...storage.scan, result: { ...result, categories: result.categories.slice(0, 3) } } } };
    show(few);
    expect(items()).toHaveLength(3);
    expect(within(region()).queryByRole("button", { name: /^Show all/ })).toBeNull();
    const none = { ...ready, storage: { ...storage, scan: { ...storage.scan, result: { ...result, categories: [] } } } };
    act(() => usePanelStore.getState().accept({ ...none, seq: ++seq }));
    expect(list()).toBeNull();
    expect(region()).toHaveTextContent("Nothing big in the folders I checked.");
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

describe("verdict suggestion (AC-9)", () => {
  const name = "See what is using the disk";

  it("with rows: no command, bumps storageFocus, focus lands on the h3", () => {
    const disk = fixtures["snapshot-health-disk"];
    const scrolled = vi.fn();
    Element.prototype.scrollIntoView = scrolled;
    show({ ...disk, storage: ready.storage });
    vi.mocked(invoke).mockClear();
    fireEvent.click(screen.getByRole("button", { name }));
    expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_system_settings")).toEqual([]);
    expect(usePanelStore.getState().storageFocus).toBe(1);
    expect(document.activeElement).toBe(within(region()).getByRole("heading", { level: 3 }));
    expect(scrolled).toHaveBeenCalledWith({ block: "start", behavior: "smooth" });
  });

  it("without rows: open_system_settings as in SPEC-0010", () => {
    show(fixtures["snapshot-health-disk"]);
    vi.mocked(invoke).mockClear();
    fireEvent.click(screen.getByRole("button", { name }));
    expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_system_settings")).toEqual([
      ["open_system_settings", { pane: "storage" }],
    ]);
    expect(usePanelStore.getState().storageFocus).toBe(0);
  });
});
