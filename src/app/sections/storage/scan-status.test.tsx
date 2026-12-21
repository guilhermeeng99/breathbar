import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import type { PanelSnapshot, RescanAck, StorageScanDto } from "@/lib/ipc";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import storageCss from "@/styles/storage.css?raw";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let events: ReturnType<typeof captureListeners>;
let seq = 700;
let reply: RescanAck;

const ready = fixtures["snapshot-scan-ready"];
const AT = ready.atUnix;

beforeEach(() => {
  resetPanelStore();
  events = captureListeners();
  mockResizeObserver();
  reply = { startedAtUnix: AT + 1, outcome: "started" };
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === "rescan_storage") return reply;
    return cmd === "get_app_icons" ? {} : null;
  });
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/** `ready` with its scan replaced and the clock moved by `dt` seconds. */
function withScan(scan: Partial<StorageScanDto>, dt = 0, base: PanelSnapshot = ready): PanelSnapshot {
  const storage = base.storage!;
  return { ...base, atUnix: base.atUnix + dt, storage: { ...storage, scan: { ...storage.scan, ...scan } } };
}

function accept(snap: PanelSnapshot) {
  act(() => usePanelStore.getState().accept({ ...snap, seq: ++seq }));
}

function show(snap: PanelSnapshot, locale: Locale = "pt-BR") {
  const view = renderPanel({ locale });
  accept(snap);
  return view;
}

const line = () => document.querySelector(".scan-line") as HTMLElement;
const button = () => within(line()).getByRole("button");
const announce = () => line().nextElementSibling as HTMLElement;
const rescans = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "rescan_storage");
const flush = () => act(async () => {});

describe("scan line (AC-7)", () => {
  it.each([
    ["pt-BR", "Verificado há 3 h", "Verificar de novo"],
    ["en", "Checked 3 h ago", "Check again"],
  ] as const)("last checked in %s", (locale, checked, rescan) => {
    show(ready, locale);
    const time = line().querySelector("time");
    expect(time).toHaveTextContent(checked);
    expect(time).toHaveAttribute("datetime", "PT10800S");
    expect(button()).toHaveTextContent(rescan);
    expect(line()).not.toHaveAttribute("aria-live");
    expect(announce()).toHaveAttribute("role", "status");
    expect(announce()).toHaveClass("sr-only");
    expect(announce()).toBeEmptyDOMElement();
  });

  it("started: one command, disabled until a newer attempt ends, then announced", async () => {
    show(ready);
    fireEvent.click(button());
    expect(rescans()).toHaveLength(1);
    expect(announce()).toHaveTextContent("Verificando as pastas…");
    await flush();
    expect(button()).toHaveAttribute("aria-disabled", "true");
    expect(line()).toHaveTextContent("Verificando as pastas…");
    expect(document.querySelector("#storage-category-list")).toHaveAttribute("aria-busy", "true");
    fireEvent.click(button());
    expect(rescans()).toHaveLength(1);
    // The next snapshots: running, then done with a newer attempt.
    accept(withScan({ running: true }, 2));
    expect(button()).toHaveAttribute("aria-disabled", "true");
    const result = { ...ready.storage!.scan.result!, finishedAtUnix: AT + 3 };
    accept(withScan({ running: false, lastAttemptUnix: AT + 3, result }, 4));
    expect(button()).not.toHaveAttribute("aria-disabled");
    expect(line().querySelector("time")).toHaveTextContent("Verificado há menos de 1 min");
    expect(announce()).toHaveTextContent("Pastas verificadas.");
  });

  it("a scan that ends before the ack arrives is still announced", async () => {
    reply = { startedAtUnix: AT - 5, outcome: "started" };
    show(ready);
    fireEvent.click(button());
    await flush();
    // lastAttemptUnix (AT − 10 800) < startedAtUnix: still running.
    expect(button()).toHaveAttribute("aria-disabled", "true");
    accept(withScan({ lastAttemptUnix: AT - 5 }, 2));
    expect(button()).not.toHaveAttribute("aria-disabled");
    expect(announce()).toHaveTextContent("Pastas verificadas.");
  });

  it("a failed attempt announces the failure and keeps the rows", async () => {
    show(ready);
    fireEvent.click(button());
    await flush();
    accept(withScan({ failed: true, lastAttemptUnix: AT + 2 }, 2));
    expect(announce()).toHaveTextContent("Não consegui verificar as pastas.");
    expect(screen.getByText("A última verificação falhou; estes são os números anteriores.")).toBeInTheDocument();
    expect(document.querySelectorAll("#storage-category-list > li")).toHaveLength(6);
  });

  it("tooSoon never disables and keeps the rows and the last-checked time", async () => {
    vi.useFakeTimers();
    reply = { startedAtUnix: AT + 1, outcome: "tooSoon" };
    show(ready);
    fireEvent.click(button());
    fireEvent.click(button());
    expect(rescans()).toHaveLength(1);
    await flush();
    expect(button()).not.toHaveAttribute("aria-disabled");
    expect(line().querySelector("time")).toHaveTextContent("Verificado há 3 h");
    expect(document.querySelectorAll("#storage-category-list > li")).toHaveLength(6);
    expect(announce()).toHaveTextContent("Pastas verificadas.");
    act(() => vi.advanceTimersByTime(1_000));
    fireEvent.click(button());
    expect(rescans()).toHaveLength(2);
  });

  it("a held ack with no newer attempt is dropped after ~10 s", async () => {
    vi.useFakeTimers();
    show(ready);
    fireEvent.click(button());
    await flush();
    act(() => vi.advanceTimersByTime(9_000));
    accept(withScan({}, 9));
    expect(button()).toHaveAttribute("aria-disabled", "true");
    act(() => vi.advanceTimersByTime(1_000));
    accept(withScan({}, 10));
    expect(button()).not.toHaveAttribute("aria-disabled");
  });

  it("a remount drops the ack and clears the announcement", async () => {
    show(ready);
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    fireEvent.click(button());
    await flush();
    expect(button()).toHaveAttribute("aria-disabled", "true");
    events.emit("panel:hidden", null);
    expect(button()).not.toHaveAttribute("aria-disabled");
    expect(announce()).toBeEmptyDOMElement();
  });

  it.each([
    ["snapshot-scan-never", "Ainda não verifiquei.", "Verificar agora"],
    ["snapshot-scan-failed", "Não consegui verificar as pastas.", "Tentar de novo"],
  ] as const)("%s: its text and button", (name, text, label) => {
    show(fixtures[name]);
    expect(screen.getByText(text)).toBeInTheDocument();
    expect(button()).toHaveTextContent(label);
    expect(line()).toHaveTextContent(text);
    expect(line().querySelector("time")).toBeNull();
    // SPEC-0025: the list is only "Outros" until the first result.
    expect(document.querySelectorAll("#storage-category-list > li")).toHaveLength(1);
  });

  it("running fixture: previous rows, busy list, disabled button, no command", () => {
    show(fixtures["snapshot-scan-running"]);
    expect(document.querySelector("#storage-category-list")).toHaveAttribute("aria-busy", "true");
    expect(line()).toHaveTextContent("Verificando as pastas…");
    expect(button()).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(button());
    expect(rescans()).toHaveLength(0);
    expect(announce()).toBeEmptyDOMElement();
  });

  /** Visible elements whose whole text is `text` (the `sr-only` status excluded). */
  const visible = (text: string) =>
    [...document.querySelectorAll("p, span")].filter((el) => el.textContent === text && !el.closest(".sr-only"));
  const statuses = (text: string) => screen.getAllByRole("status").filter((el) => el.textContent === text);

  // Regression (owner's Mac check, 2026-12-20): "Checking folders…" showed
  // twice (list and scan line) and the line offered "· Check now" while running.
  describe.each([
    ["pt-BR", "Verificando as pastas…", "Verificar agora"],
    ["en", "Checking folders…", "Check now"],
  ] as const)("running shows the text once (%s)", (locale, running, scanNow) => {
    it("first scan, no result: the line says it and offers nothing", async () => {
      show(withScan({ result: null, lastAttemptUnix: null }, 0, fixtures["snapshot-scan-never"]), locale);
      fireEvent.click(button());
      await flush();
      expect(visible(running)).toHaveLength(1);
      expect(line()).toContainElement(visible(running)[0] as HTMLElement);
      expect(statuses(running)).toHaveLength(1);
      expect(line()).not.toHaveTextContent("·");
      // Still in the DOM (focus kept), disabled, hidden unless keyboard-focused.
      expect(button()).toHaveTextContent(scanNow);
      expect(button()).toHaveAttribute("aria-disabled", "true");
      expect(button()).toHaveClass("scan-button");
    });

    it("with a previous result: rows in the list, the line says it", () => {
      show(withScan({ running: true }), locale);
      expect(visible(running)).toHaveLength(1);
      expect(line()).toContainElement(visible(running)[0] as HTMLElement);
      expect(line()).not.toHaveTextContent("·");
      expect(document.querySelectorAll("#storage-category-list > li")).toHaveLength(6);
      expect(statuses(running)).toHaveLength(0);
    });
  });

  it("the disabled button is hidden only without keyboard focus", () => {
    const start = storageCss.indexOf('.scan-button[aria-disabled="true"]:not(:focus-visible) {');
    expect(start).toBeGreaterThan(-1);
    expect(storageCss.slice(start, storageCss.indexOf("}", start))).toMatch(/clip-path: inset\(50%\)/);
  });
});
