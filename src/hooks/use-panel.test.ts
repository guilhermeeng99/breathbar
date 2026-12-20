import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockAnimationFrame } from "@/test/animation-frame";
import { mockResizeObserver } from "@/test/resize-observer";
import { usePanel } from "./use-panel";

function renderPanelHook() {
  const container = document.createElement("div");
  const card = document.createElement("main");
  return renderHook(() => usePanel({ current: container }, { current: card }));
}

beforeEach(() => {
  vi.mocked(invoke).mockResolvedValue(undefined);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("usePanel height reports", () => {
  it("coalesces a burst into one report with the latest height", () => {
    const ro = mockResizeObserver();
    const raf = mockAnimationFrame();
    renderPanelHook();

    ro.trigger(120);
    ro.trigger(150);
    ro.trigger(187.3);
    expect(raf.pending()).toBe(1);
    raf.flush();

    const calls = vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "set_panel_height");
    expect(calls).toEqual([["set_panel_height", { height: 188 }]]);

    // The next change after the frame is reported again.
    ro.trigger(200);
    raf.flush();
    expect(invoke).toHaveBeenLastCalledWith("set_panel_height", { height: 200 });
  });

  it("cancels a pending frame on unmount", () => {
    const ro = mockResizeObserver();
    const raf = mockAnimationFrame();
    const { unmount } = renderPanelHook();
    ro.trigger(150);
    unmount();
    expect(raf.pending()).toBe(0);
    expect(invoke).not.toHaveBeenCalledWith("set_panel_height", expect.anything());
  });
});

describe("usePanel listeners", () => {
  it("unlistens even when unmounted before listen() resolves", async () => {
    mockResizeObserver();
    const unlisten = vi.fn();
    let resolveListen: (fn: () => void) => void = () => {};
    vi.mocked(listen).mockImplementation(
      () => new Promise((resolve) => (resolveListen = resolve)),
    );
    const { unmount } = renderPanelHook();
    unmount();
    resolveListen(unlisten);
    await vi.waitFor(() => expect(unlisten).toHaveBeenCalled());
  });
});
