import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { fireEvent, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import panelCss from "@/styles/panel.css?raw";
import { mockAnimationFrame } from "@/test/animation-frame";
import { mockResizeObserver } from "@/test/resize-observer";
import { naturalHeight, usePanel } from "./use-panel";

function elements(scrollClient = 0) {
  const card = document.createElement("div");
  const scroll = document.createElement("main");
  const content = document.createElement("div");
  Object.defineProperty(scroll, "clientHeight", { configurable: true, value: scrollClient });
  return { card, scroll, content };
}

function renderPanelHook(els = elements()) {
  const hook = renderHook(() =>
    usePanel({
      card: { current: els.card },
      scroll: { current: els.scroll },
      content: { current: els.content },
    }),
  );
  return { ...hook, els };
}

const heightCalls = () =>
  vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "set_panel_height");

beforeEach(() => {
  vi.mocked(invoke).mockResolvedValue(undefined);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("natural height (AC-8)", () => {
  it("is card − scroll client + content", () => {
    expect(naturalHeight(400, 300, 900)).toBe(1000);
  });

  it("reports 1000 for card 400, scroll client 300, content 900, once per frame", () => {
    const ro = mockResizeObserver();
    const raf = mockAnimationFrame();
    const { els } = renderPanelHook(elements(300));
    ro.trigger(400, els.card);
    ro.trigger(850, els.content);
    ro.trigger(900.2, els.content);
    expect(raf.pending()).toBe(1);
    raf.flush();
    expect(heightCalls()).toEqual([["set_panel_height", { height: 1001 }]]);

    ro.trigger(900, els.content);
    raf.flush();
    expect(invoke).toHaveBeenLastCalledWith("set_panel_height", { height: 1000 });
  });

  it("observes the card, the scroll area and the content", () => {
    const ro = mockResizeObserver();
    const { els } = renderPanelHook();
    expect([els.card, els.scroll, els.content].every((el) => ro.observed.has(el))).toBe(true);
  });

  it("reports a taller natural height when the footer grows inside a capped card", () => {
    const ro = mockResizeObserver();
    const raf = mockAnimationFrame();
    const { els } = renderPanelHook(elements(300));
    ro.trigger(400, els.card);
    ro.trigger(900, els.content);
    raf.flush();
    expect(invoke).toHaveBeenLastCalledWith("set_panel_height", { height: 1000 });

    // The footer gains 40px: the card stays at its cap, the scroll area shrinks.
    Object.defineProperty(els.scroll, "clientHeight", { configurable: true, value: 260 });
    ro.trigger(260, els.scroll);
    raf.flush();
    expect(invoke).toHaveBeenLastCalledWith("set_panel_height", { height: 1040 });
  });

  it("uses the scroll area's fractional height, not the rounded clientHeight (regression)", () => {
    const ro = mockResizeObserver();
    const raf = mockAnimationFrame();
    const { els } = renderPanelHook(elements(300));
    // clientHeight rounds 299.6 up to 300: the old formula gave ceil(999.9) = 1000,
    // 0.3 px short of the 1000.3 needed.
    ro.trigger(400, els.card);
    ro.trigger(299.6, els.scroll);
    ro.trigger(899.9, els.content);
    raf.flush();
    expect(invoke).toHaveBeenLastCalledWith("set_panel_height", { height: 1001 });
  });

  it("main.panel-scroll has zero padding (the formula's precondition)", () => {
    const rule = /\.panel-scroll\s*\{([^}]*)\}/.exec(panelCss)?.[1] ?? "";
    expect(rule).toMatch(/padding:\s*0;/);
    expect(rule).not.toMatch(/padding-(top|bottom|block)/);
  });

  it("cancels a pending frame on unmount", () => {
    const ro = mockResizeObserver();
    const raf = mockAnimationFrame();
    const { unmount, els } = renderPanelHook();
    ro.trigger(150, els.card);
    unmount();
    expect(raf.pending()).toBe(0);
    expect(heightCalls()).toEqual([]);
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

describe("Cmd-, (SPEC-0013 AC-9)", () => {
  it("opens Settings", () => {
    mockResizeObserver();
    renderPanelHook();
    fireEvent.keyDown(document, { key: ",", metaKey: true });
    expect(invoke).toHaveBeenCalledWith("open_settings");
  });

  it("a plain comma does nothing", () => {
    mockResizeObserver();
    renderPanelHook();
    fireEvent.keyDown(document, { key: "," });
    expect(invoke).not.toHaveBeenCalledWith("open_settings");
  });
});
