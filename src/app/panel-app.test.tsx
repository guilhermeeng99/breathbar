import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { accept as acceptSnap, mockQuit, quittable, readyApps, snapshotWith } from "@/test/quit-data";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let events: ReturnType<typeof captureListeners>;

beforeEach(() => {
  resetPanelStore();
  resetQuitStore();
  events = captureListeners();
  vi.mocked(invoke).mockResolvedValue(null);
  mockResizeObserver();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

const accept = (name: keyof typeof fixtures) =>
  act(() => usePanelStore.getState().accept(fixtures[name]));

describe("PanelApp statuses (AC-7)", () => {
  it.each([
    ["pt-BR", "Lendo os dados do seu Mac…", "Sair do Breathbar"],
    ["en", "Reading your Mac's data…", "Quit Breathbar"],
  ] as const)("loading in %s", (locale, text, quit) => {
    renderPanel({ locale });
    expect(screen.getByText(text)).toBeInTheDocument();
    expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
    expect(screen.getByRole("button", { name: quit })).toBeInTheDocument();
  });

  it.each([
    ["pt-BR", "Não consegui ler os dados agora. Vou tentar de novo em instantes."],
    ["en", "I couldn't read the data right now. I'll try again in a moment."],
  ] as const)("error in %s", (locale, text) => {
    renderPanel({ locale });
    act(() => usePanelStore.getState().fail(new Error("x")));
    expect(screen.getByText(text)).toBeInTheDocument();
    expect(screen.getByRole("contentinfo")).toBeInTheDocument();
  });

  it.each([
    ["pt-BR", "Pesado"],
    ["en", "Under strain"],
  ] as const)("ready in %s shows the level word as the h1", (locale, word) => {
    renderPanel({ locale });
    accept("snapshot-strained");
    expect(screen.getByRole("heading", { level: 1, name: word })).toBeInTheDocument();
  });

  it("slots are in order and the footer is outside main", () => {
    const { container } = renderPanel();
    accept("snapshot-ok");
    const main = container.querySelector("main.panel-scroll");
    const slots = [...(main?.querySelectorAll("[data-section]") ?? [])].map((el) =>
      el.getAttribute("data-section"),
    );
    expect(slots).toEqual(["verdict", "memory", "cpu", "storage"]);
    const footer = screen.getByRole("contentinfo");
    expect(main?.contains(footer)).toBe(false);
    expect(footer.querySelector('[role="status"]')).toBeEmptyDOMElement();
  });

  it("the Quit button and Cmd-Q quit; a plain q does not", () => {
    renderPanel();
    fireEvent.keyDown(document, { key: "q" });
    expect(invoke).not.toHaveBeenCalledWith("quit_breathbar");
    fireEvent.click(screen.getByRole("button", { name: "Quit Breathbar" }));
    fireEvent.keyDown(document, { key: "q", metaKey: true });
    expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "quit_breathbar")).toHaveLength(2);
  });

  it("Esc hides the panel", () => {
    renderPanel();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(invoke).toHaveBeenCalledWith("hide_panel");
  });

  it("no M0 placeholder remains (AC-17)", () => {
    renderPanel();
    accept("snapshot-ok");
    expect(screen.queryByText(/Coming soon/)).toBeNull();
    expect(screen.queryByRole("heading", { name: "Breathbar" })).toBeNull();
  });
});

describe("PanelApp events", () => {
  it("places the arrow tip at arrowX and hides it for null", async () => {
    renderPanel();
    await vi.waitFor(() => expect(events.count("panel:will-show")).toBeGreaterThan(0));
    expect(screen.queryByTestId("panel-arrow")).toBeNull();
    events.emit("panel:will-show", { arrowX: 100 });
    const arrow = screen.getByTestId("panel-arrow");
    expect(arrow.style.left).toBe("100px");
    expect(arrow.style.transform).toBe("translateX(-50%)");
    events.emit("panel:will-show", { arrowX: null });
    expect(screen.queryByTestId("panel-arrow")).toBeNull();
  });

  // SPEC-0033 AC-10: the payload of macOS and Windows never has `noTray`.
  it("shows the no-tray line and the window look only with noTray", async () => {
    const line = "No tray icon here. On GNOME, the AppIndicator extension shows it.";
    const root = document.documentElement;
    const { container } = renderPanel();
    await vi.waitFor(() => expect(events.count("panel:will-show")).toBeGreaterThan(0));
    for (const payload of [{ arrowX: 100 }, { arrowX: null }, { arrowX: null, noTray: false }]) {
      events.emit("panel:will-show", payload);
      expect(screen.queryByText(line)).toBeNull();
      expect(root.dataset.panel).toBeUndefined();
    }

    accept("snapshot-ok");
    events.emit("panel:will-show", { arrowX: null, noTray: true });
    const shown = screen.getByText(line);
    expect(container.querySelector(".panel-view")?.firstElementChild).toBe(shown);
    expect(shown).toHaveClass("text-muted");
    expect(root.dataset.panel).toBe("window");

    // The extension was turned on: the next opening is the normal panel.
    events.emit("panel:will-show", { arrowX: null });
    expect(screen.queryByText(line)).toBeNull();
    expect(root.dataset.panel).toBeUndefined();
  });

  it("a live update replaces the heading", async () => {
    renderPanel();
    await vi.waitFor(() => expect(events.count("health:update")).toBe(1));
    events.emit("health:update", fixtures["snapshot-ok"]);
    expect(screen.getByRole("heading", { level: 1, name: "All good" })).toBeInTheDocument();
    events.emit("health:update", { ...fixtures["snapshot-strained"], seq: 999 });
    expect(screen.getByRole("heading", { level: 1, name: "Under strain" })).toBeInTheDocument();
  });
});

describe("memory and processor cards (SPEC-0025 §3.2)", () => {
  it.each([
    ["pt-BR", "Memória", "Processador"],
    ["en", "Memory", "Processor"],
  ] as const)("two cards with their own titles in %s, and no switch", (locale, memory, cpu) => {
    const { container } = renderPanel({ locale });
    accept("snapshot-ok");
    const mem = container.querySelector('[data-section="memory"]') as HTMLElement;
    const proc = container.querySelector('[data-section="cpu"]') as HTMLElement;
    expect(within(mem).getByRole("region", { name: memory })).toBeInTheDocument();
    expect(within(mem).getByRole("heading", { level: 2 })).toHaveTextContent(memory);
    expect(within(proc).getByRole("region", { name: cpu })).toBeInTheDocument();
    expect(within(proc).getByRole("heading", { level: 2 })).toHaveTextContent(cpu);
    expect(within(mem).getByRole("list", { name: memory })).toBeInTheDocument();
    expect(within(proc).getByRole("list", { name: cpu })).toBeInTheDocument();
    expect(container.querySelector("[data-apps-switch]")).toBeNull();
    expect(screen.queryByRole("radiogroup")).toBeNull();
    expect(screen.queryByRole("tablist")).toBeNull();
  });

  it("an app in both cards opens its confirmation only in the card where it was opened", () => {
    const quitCalls = mockQuit(async () => "sent");
    const { container } = renderPanel({ locale: "en" });
    acceptSnap(snapshotWith(1, readyApps([quittable("a")])));
    const card = (slot: string) => container.querySelector(`[data-section="${slot}"]`) as HTMLElement;
    const mem = card("memory");
    const proc = card("cpu");
    expect(within(mem).getByRole("button", { name: "a" })).toBeInTheDocument();
    expect(within(proc).getByRole("button", { name: "a" })).toBeInTheDocument();

    // Open from the processor card.
    fireEvent.click(within(proc).getByRole("button", { name: "a" }));
    fireEvent.click(within(proc).getByRole("button", { name: "Quit a" }));
    expect(within(proc).getByRole("group", { name: "Quit a?" })).toBeInTheDocument();
    expect(document.activeElement).toBe(within(proc).getByRole("button", { name: "Cancel" }));

    // The memory card, even expanded, shows no confirmation and no trigger.
    fireEvent.click(within(mem).getByRole("button", { name: "a" }));
    expect(within(mem).queryByRole("group", { name: "Quit a?" })).toBeNull();
    expect(within(mem).queryByRole("button", { name: "Cancel" })).toBeNull();
    expect(within(mem).queryByRole("button", { name: "Quit a" })).toBeNull();
    expect(document.querySelectorAll(".quit-confirm")).toHaveLength(1);

    // Sending: the status line speaks only in the card that opened it.
    fireEvent.click(within(proc).getByRole("button", { name: "Quit" }));
    expect(quitCalls()).toHaveLength(1);
    const statusText = (el: HTMLElement) => el.querySelector(".quit-status")?.textContent ?? "";
    expect(statusText(mem)).toBe("");
  });
});
