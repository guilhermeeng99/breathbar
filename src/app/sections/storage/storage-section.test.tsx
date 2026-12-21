import { invoke } from "@tauri-apps/api/core";
import { act, screen, within } from "@testing-library/react";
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
  [...section.querySelectorAll(".storage-note")].map((p) => p.textContent);
/** The header's "used / total" (SPEC-0025 §3.2): visible text, colour class, spoken label. */
function figure(section: HTMLElement) {
  const el = section.querySelector(".bb-section-header .bb-usage");
  if (!el) return null;
  const used = el.querySelector(".bb-usage-used");
  return {
    text: el.querySelector('[aria-hidden="true"]')?.textContent,
    tone: [...(used?.classList ?? [])].find((c) => c.startsWith("text-level-")),
    label: el.querySelector(".sr-only")?.textContent,
  };
}

describe("section text (AC-4)", () => {
  it.each([
    ["pt-BR", "455 gigabytes de 494 gigabytes em uso, Tudo certo"],
    ["en", "455 gigabytes of 494 gigabytes used, All good"],
  ] as const)("normal in %s: header figure, no bar, forecast or chip", (locale, label) => {
    const { section } = show(storage(), locale);
    expect(within(section).getByRole("heading", { level: 2 })).toHaveTextContent(
      locale === "en" ? "Storage" : "Armazenamento",
    );
    expect(figure(section)).toEqual({ text: "455 GB / 494 GB", tone: "text-level-ok", label });
    expect(lines(section)).toEqual([]);
    // SPEC-0025: no level chip, no manage button, no free-space headline,
    // no disk bar, no forecast, no Detalhes (owner, 2026-12-21).
    expect(section.querySelector(".bb-chip")).toBeNull();
    expect(within(section).queryByRole("button", { name: /manage|gerenciar|details|detalhes/i })).toBeNull();
    expect(section.querySelector(".storage-headline")).toBeNull();
    expect(section.querySelector(".storage-bar")).toBeNull();
    expect(section).not.toHaveTextContent(locale === "en" ? "Full in" : "Enche em");
  });

  it.each([
    ["pt-BR", "491 gigabytes de 494 gigabytes em uso, Disco cheio"],
    ["en", "491 gigabytes of 494 gigabytes used, Disk full"],
  ] as const)("real free in %s: used agrees with the red level, no note", (locale, label) => {
    const { section } = show(
      storage({ available: 400 * GB, realFree: 3 * GB, level: "critical", byRealFree: true, forecastDays: 9 }),
      locale,
    );
    expect(figure(section)).toEqual({ text: "491 GB / 494 GB", tone: "text-level-critical", label });
    expect(lines(section)).toEqual([]);
  });

  it("real free not below available: Finder's number", () => {
    const { section } = show(
      storage({ available: 12 * GB, realFree: 12 * GB, level: "critical", byRealFree: true }),
      "pt-BR",
    );
    expect(figure(section)?.text).toBe("482 GB / 494 GB");
    expect(figure(section)?.tone).toBe("text-level-critical");
  });

  it.each([
    ["pt-BR", "Disco quase cheio"],
    ["en", "Disk almost full"],
  ] as const)("level Low in %s: amber figure, the words only for VoiceOver", (locale, words) => {
    const { section } = show(storage({ level: "low", available: 20 * GB }), locale);
    const f = figure(section);
    expect(f?.text).toBe("474 GB / 494 GB");
    expect(f?.tone).toBe("text-level-strained");
    expect(f?.label?.endsWith(`, ${words}`)).toBe(true);
    expect(f?.text).not.toContain(words);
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
    expect(figure(section)).toBeNull();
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

  it("capacity 0: no list, one console.error", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const { section } = show(storage({ capacity: 0 }));
    expect(within(section).queryByRole("list", { name: "Storage" })).toBeNull();
    expect(figure(section)).toBeNull();
    expect(error).toHaveBeenCalledTimes(1);
  });
});

describe("Others before the first scan (SPEC-0025 §3.2)", () => {
  it.each([
    ["pt-BR", "Armazenamento", "Outros", "cerca de 455 GB", "Ainda não verifiquei."],
    ["en", "Storage", "Others", "about 455 GB", "Not checked yet."],
  ] as const)("%s: only Others, the whole used amount, and the scan line", (locale, title, others, value, never) => {
    const { section } = show(storage(), locale);
    const list = within(section).getByRole("list", { name: title });
    const items = within(list).getAllByRole("listitem");
    expect(items).toHaveLength(1);
    expect(items[0]).toHaveTextContent(`${others}${value}`);
    expect(within(section).queryAllByRole("meter")).toEqual([]);
    expect(section.querySelector(".scan-line")).toHaveTextContent(never);
  });
});

describe("catalog (AC-10)", () => {
  const table: [string, string, string][] = [
    ["title", "Armazenamento", "Storage"],
    ["figureLabel", "{used} de {total} em uso, {level}", "{used} of {total} used, {level}"],
    ["reading", "Lendo o disco…", "Reading the disk…"],
    ["unavailable", "Não consegui ler o disco.", "Couldn't read the disk."],
    ["openFailed", "Não consegui abrir os Ajustes do Sistema.", "Couldn't open System Settings."],
    ["others", "Outros", "Others"],
    ["othersValue", "cerca de {size}", "about {size}"],
    [
      "othersNote",
      "Inclui o macOS, os apps e os arquivos que não verifiquei. O valor é aproximado.",
      "Includes macOS, apps and files I didn't check. The value is approximate.",
    ],
  ];
  const get = (catalog: object, key: string) =>
    key.split(".").reduce<unknown>((node, part) => (node as Record<string, unknown>)?.[part], catalog);
  it.each([
    "manage",
    "of",
    "freeWord",
    "freeRealWord",
    "forecast",
    "forecastOne",
    "realFreeNote",
    "details",
    "legend",
    "meterLabel",
    "meterText",
    "scan.heading",
    "scan.showAll",
    "scan.showFewer",
    "scan.nothingBig",
    "scan.copies",
    "scan.copiesOne",
  ])("storage.%s is gone (SPEC-0025)", (key) => {
    expect(get(ptBR.storage, key)).toBeUndefined();
    expect(get(en.storage, key)).toBeUndefined();
  });
  it.each(table)("storage.%s", (key, pt, enText) => {
    expect(get(ptBR.storage, key)).toBe(pt);
    expect(get(en.storage, key)).toBe(enText);
  });
});
