import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import en from "../../../../locales/en.json";
import ptBR from "../../../../locales/pt-BR.json";
import type { Locale } from "@/lib/i18n";
import type { StorageDto } from "@/lib/ipc";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let events: ReturnType<typeof captureListeners>;
let seq = 100;

beforeEach(() => {
  resetPanelStore();
  events = captureListeners();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockResolvedValue(null);
  mockResizeObserver();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const CAP = 494_332_366_848;
const GB = 1_000_000_000;

function storage(extra: Partial<StorageDto> = {}): StorageDto {
  return {
    capacity: CAP,
    available: 38_400_000_000,
    realFree: 22_000_000_000,
    forecastDays: 12,
    level: "ok",
    byRealFree: false,
    access: { fda: "unknown", awaitingGrant: false, scanned: false, places: [], blockedCount: 0 },
    scan: { running: false, lastAttemptUnix: null, failed: false, result: null },
    ...extra,
  };
}

function show(s: StorageDto | null, locale: Locale = "en") {
  const view = renderPanel({ locale });
  act(() => usePanelStore.getState().accept({ ...fixtures["snapshot-ok"], seq: ++seq, storage: s }));
  const section = screen.getByRole("region", { name: locale === "en" ? "Storage" : "Armazenamento" });
  return { ...view, section };
}

const lines = (section: HTMLElement) =>
  [...section.querySelectorAll(".storage-secondary")].map((p) => p.textContent);
const headline = (section: HTMLElement) =>
  section.querySelector(".storage-headline > span")?.textContent;
const chip = (section: HTMLElement) => section.querySelector(".bb-chip")?.textContent ?? null;

describe("section text (AC-4)", () => {
  it.each([
    ["pt-BR", "38 GB livres", "de 494 GB · enche em ~12 dias", "enche em ~1 dia", "de 494 GB"],
    ["en", "38 GB free", "of 494 GB · full in ~12 days", "full in ~1 day", "of 494 GB"],
  ] as const)("normal, forecast and no forecast in %s", (locale, head, line2, one, plain) => {
    const { section, unmount } = show(storage(), locale);
    expect(within(section).getByRole("heading", { level: 2 })).toHaveTextContent(
      locale === "en" ? "Storage" : "Armazenamento",
    );
    expect(headline(section)).toBe(head);
    expect(lines(section)).toEqual([line2]);
    expect(chip(section)).toBeNull();
    act(() => usePanelStore.getState().accept({ ...fixtures["snapshot-ok"], seq: ++seq, storage: storage({ forecastDays: 1 }) }));
    expect(lines(section)[0]).toContain(one);
    act(() => usePanelStore.getState().accept({ ...fixtures["snapshot-ok"], seq: ++seq, storage: storage({ forecastDays: null }) }));
    expect(lines(section)).toEqual([plain]);
    unmount();
  });

  it.each([
    ["pt-BR", "3,0 GB realmente livres", "Disco cheio"],
    ["en", "3.0 GB actually free", "Disk full"],
  ] as const)("real free in %s: headline, note, chip, no forecast", (locale, head, words) => {
    const { section } = show(
      storage({ available: 400 * GB, realFree: 3 * GB, level: "critical", byRealFree: true, forecastDays: 9 }),
      locale,
    );
    expect(headline(section)).toBe(head);
    const [line2, note] = lines(section);
    expect(line2).toBe(locale === "en" ? "of 494 GB" : "de 494 GB");
    expect(note).toContain("400 GB");
    expect(chip(section)).toBe(words);
  });

  it("real free not below available: plain headline, no note", () => {
    const { section } = show(
      storage({ available: 12 * GB, realFree: 12 * GB, level: "critical", byRealFree: true }),
      "pt-BR",
    );
    expect(headline(section)).toBe("12 GB livres");
    expect(lines(section)).toEqual(["de 494 GB"]);
    expect(chip(section)).toBe("Disco cheio");
  });

  it.each([
    ["pt-BR", "Disco quase cheio"],
    ["en", "Disk almost full"],
  ] as const)("level Low chip in %s", (locale, words) => {
    const { section } = show(storage({ level: "low", available: 20 * GB }), locale);
    expect(section.querySelector(".bb-chip--strained")).toHaveTextContent(words);
  });

  it.each([
    ["pt-BR", "Lendo o disco…", "Não consegui ler o disco."],
    ["en", "Reading the disk…", "Couldn't read the disk."],
  ] as const)("no storage in %s: reading, then unavailable 15 s after panel:shown", async (locale, reading, failed) => {
    vi.useFakeTimers();
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const { section } = show(null, locale);
    await act(async () => {});
    expect(lines(section)).toEqual([reading]);
    expect(within(section).queryByRole("meter")).toBeNull();
    events.emit("panel:shown", null);
    act(() => vi.advanceTimersByTime(14_999));
    expect(lines(section)).toEqual([reading]);
    act(() => vi.advanceTimersByTime(1));
    expect(lines(section)).toEqual([failed]);
    expect(error.mock.calls.filter(([m]) => String(m).startsWith("storage:"))).toHaveLength(1);
  });

  it("first open: panel:shown before the section mounts still times out 15 s after it", async () => {
    vi.useFakeTimers();
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    renderPanel({ locale: "en" });
    await act(async () => {});
    expect(usePanelStore.getState().status).toBe("loading");
    events.emit("panel:shown", null);
    act(() => vi.advanceTimersByTime(2_000));
    act(() => usePanelStore.getState().accept({ ...fixtures["snapshot-ok"], seq: ++seq, storage: null }));
    const section = screen.getByRole("region", { name: "Storage" });
    expect(lines(section)).toEqual(["Reading the disk…"]);
    act(() => vi.advanceTimersByTime(12_999));
    expect(lines(section)).toEqual(["Reading the disk…"]);
    act(() => vi.advanceTimersByTime(1));
    expect(lines(section)).toEqual(["Couldn't read the disk."]);
    expect(error.mock.calls.filter(([m]) => String(m).startsWith("storage:"))).toHaveLength(1);
  });

  it("capacity 0: no bar, one console.error", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const { section } = show(storage({ capacity: 0 }));
    expect(within(section).queryByRole("meter")).toBeNull();
    expect(error).toHaveBeenCalledTimes(1);
  });
});

describe("meter (AC-5)", () => {
  it("role, label, value, segments and level", () => {
    const { section } = show(storage());
    const meter = within(section).getByRole("meter", { name: "Disk usage" });
    expect(meter).toHaveAttribute("aria-valuenow", "92");
    expect(meter).toHaveAttribute(
      "aria-valuetext",
      "455 gigabytes used (92%), 16 gigabytes that macOS frees on its own, 22 gigabytes free right now, of 494 gigabytes",
    );
    expect(meter).toHaveAttribute("data-level", "ok");
    const segs = [...meter.children];
    expect(segs.map((s) => s.className.split(" ")[1])).toEqual([
      "storage-seg--used",
      "storage-seg--purgeable",
      "storage-seg--free",
    ]);
    for (const s of segs) expect(s).toHaveAttribute("aria-hidden", "true");
  });

  it("level Low in pt-BR ends with the words; 1-byte purgeable gets .min-seg", () => {
    const { section } = show(storage({ level: "low", available: 22 * GB + 1, realFree: 22 * GB }), "pt-BR");
    const meter = within(section).getByRole("meter", { name: "Uso do disco" });
    expect(meter).toHaveAttribute("data-level", "low");
    expect(meter.getAttribute("aria-valuetext")).toMatch(/\. Disco quase cheio$/);
    expect(meter.querySelector(".storage-seg--purgeable")).toHaveClass("min-seg");
  });
});

describe("Detalhes (AC-6)", () => {
  it("collapsed by default, toggles, lists values, collapsed again after reset", async () => {
    const { section } = show(storage({ available: 38 * GB }));
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    const button = () => within(screen.getByRole("region", { name: "Storage" })).getByRole("button", { name: "Details" });
    expect(button()).toHaveAttribute("aria-expanded", "false");
    expect(button().tagName).toBe("BUTTON"); // Enter and Space activate a native button.
    expect(section.querySelector("dl")).toBeNull();
    fireEvent.click(button());
    expect(button()).toHaveAttribute("aria-expanded", "true");
    const dl = screen.getByRole("region", { name: "Storage" }).querySelector("dl#storage-details");
    expect(button()).toHaveAttribute("aria-controls", "storage-details");
    const rows = [...(dl?.querySelectorAll(".storage-legend-row") ?? [])].map((r) => r.textContent);
    expect(rows).toEqual([
      "Used456 GB",
      "macOS frees this on its own if needed (purgeable)16 GB",
      "Free right now22 GB",
    ]);
    fireEvent.click(button());
    expect(button()).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(button());
    events.emit("panel:hidden", null);
    expect(button()).toHaveAttribute("aria-expanded", "false");
  });
});

describe("manage button (AC-7)", () => {
  const opens = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_system_settings");

  it("one command per click burst; a rejection fills the status, cleared by the reset", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockImplementation((cmd) =>
      cmd === "open_system_settings" ? Promise.reject(new Error("notOpened")) : Promise.resolve(null),
    );
    const { section } = show(storage());
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    // SPEC-0020 adds the scan line's sr-only status: SPEC-0012's is `.storage-status`.
    const status = () => screen.getByRole("region", { name: "Storage" }).querySelector(":scope > .storage-status") as HTMLElement;
    expect(status()).toBeEmptyDOMElement();
    const manage = within(section).getByRole("button", { name: "Manage storage" });
    fireEvent.click(manage);
    fireEvent.click(manage);
    expect(opens()).toEqual([["open_system_settings", { pane: "storage" }]]);
    await vi.waitFor(() => expect(status()).toHaveTextContent("Couldn't open System Settings."));
    expect(console.error).toHaveBeenCalled();
    events.emit("panel:hidden", null);
    expect(status()).toBeEmptyDOMElement();
    expect(section.querySelector("a[href]")).toBeNull();
  });
});

describe("catalog (AC-10)", () => {
  const table: [string, string, string][] = [
    ["title", "Armazenamento", "Storage"],
    ["free", "{free} livres", "{free} free"],
    ["freeReal", "{free} realmente livres", "{free} actually free"],
    ["of", "de {capacity}", "of {capacity}"],
    ["forecast", "enche em ~{days} dias", "full in ~{days} days"],
    ["forecastOne", "enche em ~1 dia", "full in ~1 day"],
    [
      "realFreeNote",
      "O Finder conta {available} livres, mas parte disso o macOS ainda precisa liberar.",
      "Finder counts {available} free, but macOS still has to clear part of it.",
    ],
    ["reading", "Lendo o disco…", "Reading the disk…"],
    ["unavailable", "Não consegui ler o disco.", "Couldn't read the disk."],
    ["manage", "Gerenciar armazenamento", "Manage storage"],
    ["openFailed", "Não consegui abrir os Ajustes do Sistema.", "Couldn't open System Settings."],
    ["details", "Detalhes", "Details"],
    ["legend.used", "Usado", "Used"],
    [
      "legend.purgeable",
      "O macOS libera sozinho se precisar (purgeable)",
      "macOS frees this on its own if needed (purgeable)",
    ],
    ["legend.free", "Livre agora", "Free right now"],
    ["meterLabel", "Uso do disco", "Disk usage"],
    [
      "meterText",
      "{used} usados ({percent}), {purgeable} que o macOS libera sozinho, {free} livres agora, de {capacity}",
      "{used} used ({percent}), {purgeable} that macOS frees on its own, {free} free right now, of {capacity}",
    ],
  ];
  const get = (catalog: object, key: string) =>
    key.split(".").reduce<unknown>((node, part) => (node as Record<string, unknown>)?.[part], catalog);
  it.each(table)("storage.%s", (key, pt, enText) => {
    expect(get(ptBR.storage, key)).toBe(pt);
    expect(get(en.storage, key)).toBe(enText);
  });
});
