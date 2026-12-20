import { invoke } from "@tauri-apps/api/core";
import { type EventCallback, listen } from "@tauri-apps/api/event";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockAnimationFrame } from "@/test/animation-frame";
import { mockResizeObserver } from "@/test/resize-observer";
import { PanelApp } from "./panel-app";

const handlers = new Map<string, EventCallback<unknown>>();

beforeEach(() => {
  handlers.clear();
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    handlers.set(name, handler as EventCallback<unknown>);
    return () => handlers.delete(name);
  });
  vi.mocked(invoke).mockResolvedValue(undefined);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

function emit(name: string, payload: unknown) {
  act(() => handlers.get(name)?.({ event: name, id: 1, payload }));
}

describe("PanelApp", () => {
  it("renders in Portuguese for pt-BR", () => {
    mockResizeObserver();
    render(<PanelApp languages={["pt-BR"]} />);
    expect(screen.getByRole("heading", { name: "Breathbar" })).toBeInTheDocument();
    expect(screen.getByText("Em breve: como está o seu Mac.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sair do Breathbar" })).toBeInTheDocument();
  });

  it("renders in English for en-US", () => {
    mockResizeObserver();
    render(<PanelApp languages={["en-US"]} />);
    expect(screen.getByText("Coming soon: how your Mac is doing.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Quit Breathbar" })).toBeInTheDocument();
  });

  it("Esc hides the panel", () => {
    mockResizeObserver();
    render(<PanelApp languages={["en"]} />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(invoke).toHaveBeenCalledWith("hide_panel");
  });

  it("Cmd-Q and the button quit", () => {
    mockResizeObserver();
    render(<PanelApp languages={["en"]} />);
    fireEvent.keyDown(document, { key: "q", metaKey: true });
    fireEvent.click(screen.getByRole("button", { name: "Quit Breathbar" }));
    expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "quit_breathbar")).toHaveLength(2);
  });

  it("a plain q does not quit", () => {
    mockResizeObserver();
    render(<PanelApp languages={["en"]} />);
    fireEvent.keyDown(document, { key: "q" });
    expect(invoke).not.toHaveBeenCalledWith("quit_breathbar");
  });

  it("reports the card's border-box height", () => {
    const ro = mockResizeObserver();
    const raf = mockAnimationFrame();
    render(<PanelApp languages={["en"]} />);
    ro.trigger(187.3);
    raf.flush();
    expect(invoke).toHaveBeenCalledWith("set_panel_height", { height: 188 });
  });

  it("places the arrow tip at arrowX and hides it for null", async () => {
    mockResizeObserver();
    render(<PanelApp languages={["en"]} />);
    await vi.waitFor(() => expect(handlers.has("panel:will-show")).toBe(true));
    expect(screen.queryByTestId("panel-arrow")).toBeNull();

    emit("panel:will-show", { arrowX: 100 });
    const arrow = screen.getByTestId("panel-arrow");
    expect(arrow.style.left).toBe("100px");
    expect(arrow.style.transform).toBe("translateX(-50%)");

    emit("panel:will-show", { arrowX: null });
    expect(screen.queryByTestId("panel-arrow")).toBeNull();
  });

  it("focuses the container on panel:shown", async () => {
    mockResizeObserver();
    const { container } = render(<PanelApp languages={["en"]} />);
    await vi.waitFor(() => expect(handlers.has("panel:shown")).toBe(true));
    emit("panel:shown", null);
    expect(document.activeElement).toBe(container.firstElementChild);
  });
});
