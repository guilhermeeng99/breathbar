import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, renderPanel } from "@/test/render-panel";
import { createPlayer, QUIT_MS } from "./player";
import { SCENES, sceneSnapshot, withoutApp } from "./scenes";

beforeEach(() => {
  resetPanelStore();
  captureListeners();
  mockResizeObserver();
  vi.mocked(invoke).mockResolvedValue(null);
});

afterEach(() => void vi.useRealTimers());

const LINE = {
  ok: null,
  strained: "Not enough memory: open apps need more than your Mac has free.",
  // A full disk, which the Storage card's own figure shows.
  critical: null,
};

const line = () =>
  screen.getByRole("region", { name: "Memory" }).querySelector(".apps-reason")?.textContent ?? null;

describe("the demo's Memory card (SPEC-0029 AC-10)", () => {
  it.each(SCENES)("scene %s", (name) => {
    renderPanel();
    act(() => usePanelStore.getState().accept(sceneSnapshot(name, 1, 1_800_000_000)));
    expect(line()).toBe(LINE[name]);
    expect(document.querySelectorAll(".apps-reason")).toHaveLength(LINE[name] === null ? 0 : 1);
  });

  // The demo's main flow, with a mouse, in a browser that focuses what is clicked.
  it("quitting an app by mouse clears the line once the pointer leaves", async () => {
    vi.useFakeTimers();
    const player = createPlayer("strained", (s) => usePanelStore.getState().accept(s));
    vi.mocked(invoke).mockImplementation(async (cmd, args) => {
      if (cmd === "get_snapshot") return player.snapshot();
      return cmd === "quit_app" ? player.quit((args as { key: string }).key) : null;
    });
    renderPanel();
    act(() => usePanelStore.getState().accept(player.snapshot()));
    const panel = document.querySelector(".panel-card") as HTMLElement;
    const card = screen.getByRole("region", { name: "Memory" });
    const memory = within(card);
    const click = (button: HTMLElement) => {
      fireEvent.pointerMove(button);
      fireEvent.pointerDown(button);
      act(() => button.focus());
      fireEvent.click(button);
    };
    // The first row is Google Chrome; the button shows on hover.
    click(card.querySelector(".quit-hover") as HTMLElement);
    click(within(memory.getByRole("group", { name: "Quit Google Chrome?" })).getByRole("button", { name: "Quit" }));
    await act(() => vi.advanceTimersByTimeAsync(QUIT_MS * 2));
    const used = () => memory.getByText("8.7 GB", { exact: false, selector: ".bb-usage-used" });
    expect(used()).toHaveClass("text-level-ok");
    expect(line()).toBe(LINE.strained);
    expect(panel).toContainElement(document.activeElement as HTMLElement);
    fireEvent.pointerLeave(panel);
    expect(line()).toBeNull();
  });

  it("quitting the culprit clears the line", () => {
    renderPanel();
    const strained = sceneSnapshot("strained", 1, 1_800_000_000);
    act(() => usePanelStore.getState().accept(strained));
    act(() => usePanelStore.getState().accept(withoutApp(strained, "chrome", 2)));
    expect(line()).toBeNull();
  });
});
