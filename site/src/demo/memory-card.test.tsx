import { act, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, renderPanel } from "@/test/render-panel";
import { SCENES, sceneSnapshot, withoutApp } from "./scenes";

beforeEach(() => {
  resetPanelStore();
  captureListeners();
  mockResizeObserver();
  vi.mocked(invoke).mockResolvedValue(null);
});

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

  it("quitting the culprit clears the line", () => {
    renderPanel();
    const strained = sceneSnapshot("strained", 1, 1_800_000_000);
    act(() => usePanelStore.getState().accept(strained));
    act(() => usePanelStore.getState().accept(withoutApp(strained, "chrome", 2)));
    expect(line()).toBeNull();
  });
});
