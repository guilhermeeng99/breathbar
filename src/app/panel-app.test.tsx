import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let events: ReturnType<typeof captureListeners>;

beforeEach(() => {
  resetPanelStore();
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
    expect(slots).toEqual(["verdict", "why", "apps", "storage"]);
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

  it("a live update replaces the heading", async () => {
    renderPanel();
    await vi.waitFor(() => expect(events.count("health:update")).toBe(1));
    events.emit("health:update", fixtures["snapshot-ok"]);
    expect(screen.getByRole("heading", { level: 1, name: "All good" })).toBeInTheDocument();
    events.emit("health:update", { ...fixtures["snapshot-strained"], seq: 999 });
    expect(screen.getByRole("heading", { level: 1, name: "Under strain" })).toBeInTheDocument();
  });
});
