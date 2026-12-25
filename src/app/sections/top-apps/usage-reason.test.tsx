import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PanelSnapshot, ReasonDto, UsageDto } from "@/lib/ipc";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let events: ReturnType<typeof captureListeners>;
let seq = 0;

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
  events = captureListeners();
  mockResizeObserver();
  vi.mocked(invoke).mockImplementation(async () => null);
  seq = 0;
});

function accept(usage: Partial<UsageDto>) {
  const base = fixtures["snapshot-ok"] as PanelSnapshot;
  const snapshot: PanelSnapshot = { ...base, seq: ++seq, usage: { ...base.usage, ...usage } };
  act(() => usePanelStore.getState().accept(snapshot));
}

function reason(over: Partial<ReasonDto> & Pick<ReasonDto, "kind" | "dimension">): ReasonDto {
  return {
    severity: "strained",
    sinceUnix: 1_800_000_000,
    temporary: false,
    value: null,
    byRealFree: false,
    appKey: null,
    culprits: [],
    ...over,
  };
}

const swapping = reason({ kind: "swapping", dimension: "memory", value: 2e9 });
const runaway = reason({
  kind: "cpuRunaway",
  dimension: "cpu",
  appKey: "com.docker.docker",
  culprits: [{ key: "com.docker.docker", name: "Docker", memoryBytes: 1e9, cpuPct: 9, cause: null }],
});
const OK = { memoryLevel: "ok", memoryReason: null, memoryEasing: false } as const;
const SWAPPING = { memoryLevel: "strained", memoryReason: swapping, memoryEasing: false } as const;
const SWAP_LINE = "Your Mac is using the disk as extra memory.";

const card = (name: string) => screen.getByRole("region", { name });
const line = (name: string) => card(name).querySelector(".apps-reason")?.textContent ?? null;
const used = (name: string) => card(name).querySelector(".bb-usage-used") as HTMLElement;
const panel = () => document.querySelector(".panel-card") as HTMLElement;

describe("the reason line (SPEC-0029 AC-7)", () => {
  it("is there only while the card's level is not OK", () => {
    renderPanel();
    accept(OK);
    expect([line("Memory"), line("Processor")]).toEqual([null, null]);
    accept(SWAPPING);
    expect([line("Memory"), line("Processor")]).toEqual([SWAP_LINE, null]);
    accept({ ...OK, cpuLevel: "strained", cpuReason: runaway });
    expect([line("Memory"), line("Processor")]).toEqual([null, "Docker is using the processor in the background."]);
  });

  it("says when it is easing", () => {
    renderPanel();
    accept({ ...SWAPPING, memoryEasing: true });
    expect(line("Memory")).toBe(`${SWAP_LINE} It's easing now.`);
  });

  it("pt-BR, and a Critical one says that memory is short", () => {
    renderPanel({ locale: "pt-BR" });
    accept({ ...SWAPPING, memoryEasing: true });
    expect(line("Memória")).toBe("O Mac está usando o disco como memória extra. Já está melhorando.");
    accept({ memoryLevel: "critical", memoryReason: { ...swapping, severity: "critical" } });
    expect(line("Memória")).toBe("Falta memória: o Mac está usando o disco como memória extra.");
  });

  it("is read after the figure and is not a live region", () => {
    renderPanel();
    accept(SWAPPING);
    const p = card("Memory").querySelector(".apps-reason") as HTMLElement;
    const figure = card("Memory").querySelector(".bb-usage") as HTMLElement;
    expect(figure.compareDocumentPosition(p) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(p.closest("[aria-live], [role=status], [role=alert]")).toBeNull();
  });
});

describe("nothing moves under the pointer (SPEC-0029 AC-8)", () => {
  it.each([
    ["the Processor card", () => card("Processor")],
    ["the footer", () => screen.getByRole("button", { name: "Quit Breathbar" })],
  ])("pointer in %s: the lines wait, the colours do not", (_, target) => {
    renderPanel();
    accept(OK);
    fireEvent.pointerOver(target());
    accept(SWAPPING);
    expect(line("Memory")).toBeNull();
    expect(used("Memory")).toHaveClass("text-level-strained");
    fireEvent.pointerLeave(panel());
    expect(line("Memory")).toBe(SWAP_LINE);
  });

  it("a shown line neither changes nor goes away", () => {
    renderPanel();
    accept(SWAPPING);
    fireEvent.pointerOver(card("Memory"));
    accept({ ...SWAPPING, memoryEasing: true });
    expect(line("Memory")).toBe(SWAP_LINE);
    accept(OK);
    expect(line("Memory")).toBe(SWAP_LINE);
    expect(used("Memory")).toHaveClass("text-level-ok");
    fireEvent.pointerLeave(panel());
    expect(line("Memory")).toBeNull();
  });

  it("waits for the focus of a control, not for the scroll area's", () => {
    renderPanel();
    accept(OK);
    // Where the focus rests while nobody uses the keyboard (SPEC-0009 §3.7).
    act(() => (document.querySelector("main.panel-scroll") as HTMLElement).focus());
    accept(SWAPPING);
    expect(line("Memory")).toBe(SWAP_LINE);
    const quit = screen.getByRole("button", { name: "Quit Breathbar" });
    act(() => quit.focus());
    accept(OK);
    expect(line("Memory")).toBe(SWAP_LINE);
    act(() => quit.blur());
    expect(line("Memory")).toBeNull();
  });

  it("a clicked control's focus holds nothing once the pointer leaves; the next key does", () => {
    renderPanel();
    accept(SWAPPING);
    const quit = screen.getByRole("button", { name: "Quit Breathbar" });
    // A key put the focus there, then the pointer took over.
    act(() => quit.focus());
    fireEvent.pointerOver(quit);
    fireEvent.pointerDown(quit);
    accept(OK);
    expect(line("Memory")).toBe(SWAP_LINE);
    fireEvent.pointerLeave(panel());
    expect(line("Memory")).toBeNull();
    // Focus moved by script after a click, as when a confirmation closes.
    act(() => screen.getByRole("button", { name: "Settings" }).focus());
    accept(SWAPPING);
    expect(line("Memory")).toBe(SWAP_LINE);
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Tab" });
    accept(OK);
    expect(line("Memory")).toBe(SWAP_LINE);
  });

  // WebKit: a click in the footer focuses `.panel-root`, outside the card.
  it("the first Tab after a click in the footer holds the lines", () => {
    renderPanel();
    accept(SWAPPING);
    const root = document.querySelector(".panel-root") as HTMLElement;
    fireEvent.pointerDown(document.querySelector(".panel-footer") as HTMLElement);
    act(() => root.focus());
    fireEvent.pointerLeave(panel());
    fireEvent.keyDown(root, { key: "Tab" });
    accept({ ...SWAPPING, memoryEasing: true });
    expect(line("Memory")).toBe(`${SWAP_LINE} It's easing now.`);
    act(() => screen.getByRole("button", { name: "Settings" }).focus());
    accept(OK);
    expect(line("Memory")).toBe(`${SWAP_LINE} It's easing now.`);
  });

  it("forgets a click when the panel hides", async () => {
    renderPanel();
    accept(OK);
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    fireEvent.pointerDown(card("Memory"));
    act(() => events.emit("panel:hidden", null));
    act(() => screen.getByRole("button", { name: "Settings" }).focus());
    accept(SWAPPING);
    expect(line("Memory")).toBeNull();
  });

  it("a panel hidden under the pointer starts fresh, and a move holds it again", async () => {
    renderPanel();
    accept(OK);
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    fireEvent.pointerOver(card("Memory"));
    events.emit("panel:hidden", null);
    accept(SWAPPING);
    expect(line("Memory")).toBe(SWAP_LINE);
    fireEvent.pointerMove(card("Memory"));
    accept(OK);
    expect(line("Memory")).toBe(SWAP_LINE);
  });
});
