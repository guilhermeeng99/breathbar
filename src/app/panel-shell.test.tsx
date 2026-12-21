import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Translate } from "@/lib/i18n";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockAnimationFrame } from "@/test/animation-frame";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let events: ReturnType<typeof captureListeners>;

beforeEach(() => {
  resetPanelStore();
  events = captureListeners();
  vi.mocked(invoke).mockResolvedValue(null);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

function Expandable() {
  const [open, setOpen] = useState(false);
  return (
    <button type="button" onClick={() => setOpen(true)}>
      {open ? "expanded" : "collapsed"}
    </button>
  );
}

/** Rows keyed by app key, like SPEC-0011's list. */
function Rows() {
  const snap = usePanelStore((s) => s.snapshot);
  const rows = snap?.apps.status === "ready" ? snap.apps.rows.slice(0, 3) : [];
  return (
    <ul>
      {rows.map((r) => (
        <li key={r.key}>
          <button type="button" data-user-data>
            {r.name}
          </button>
        </li>
      ))}
    </ul>
  );
}

const accept = (seq: number, rows = fixtures["snapshot-ok"].apps) =>
  act(() => usePanelStore.getState().accept({ ...fixtures["snapshot-ok"], seq, apps: rows }));

describe("home view (AC-9)", () => {
  it("resets local state and scroll on panel:hidden, and keeps observing content", async () => {
    const ro = mockResizeObserver();
    const raf = mockAnimationFrame();
    const { container } = renderPanel({ sections: { memory: <Expandable />, cpu: null } });
    accept(1);
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    fireEvent.click(screen.getByRole("button", { name: "collapsed" }));
    expect(screen.getByRole("button", { name: "expanded" })).toBeInTheDocument();
    const scroll = container.querySelector("main.panel-scroll") as HTMLElement;
    scroll.scrollTop = 120;

    events.emit("panel:hidden", null);
    expect(screen.getByRole("button", { name: "collapsed" })).toBeInTheDocument();
    expect(scroll.scrollTop).toBe(0);

    const content = container.querySelector(".panel-content") as HTMLElement;
    expect(content.isConnected && ro.observed.has(content)).toBe(true);
    const card = container.querySelector(".panel-card") as HTMLElement;
    ro.trigger(200, card);
    ro.trigger(640, content);
    raf.flush();
    // jsdom: clientHeight 0, so natural = 200 − 0 + 640.
    expect(invoke).toHaveBeenLastCalledWith("set_panel_height", { height: 840 });
  });
});

describe("focus (AC-10)", () => {
  it("panel:shown focuses the scroll area", async () => {
    mockResizeObserver();
    const { container } = renderPanel();
    // usePanel (focus) and usePanelFeed (shownAt) both listen.
    await vi.waitFor(() => expect(events.count("panel:shown")).toBe(2));
    (document.activeElement as HTMLElement | null)?.blur();
    events.emit("panel:shown", null);
    expect(document.activeElement).toBe(container.querySelector("main.panel-scroll"));
  });

  it("returns focus to the scroll area when the focused row disappears", () => {
    mockResizeObserver();
    const { container } = renderPanel({ sections: { memory: <Rows />, cpu: null } });
    accept(1);
    const first = fixtures["snapshot-ok"].apps;
    if (first.status !== "ready") throw new Error("fixture");
    const target = screen.getByRole("button", { name: first.rows[0]?.name });
    target.focus();
    accept(2, { ...first, rows: first.rows.slice(1) });
    expect(target.isConnected).toBe(false);
    expect(document.activeElement).toBe(container.querySelector("main.panel-scroll"));
  });

  it("keeps focus on a row whose key is still present", () => {
    mockResizeObserver();
    renderPanel({ sections: { memory: <Rows />, cpu: null } });
    accept(1);
    const first = fixtures["snapshot-ok"].apps;
    if (first.status !== "ready") throw new Error("fixture");
    const target = screen.getByRole("button", { name: first.rows[1]?.name });
    target.focus();
    accept(2, { ...first, rows: first.rows.slice(1) });
    expect(document.activeElement).toBe(target);
  });
});

describe("no hard-coded user text (AC-13)", () => {
  const keyT: Translate = (key) => `⟦${key}⟧`;
  // A bare formatted size ("38 GB", SPEC-0025's storage headline) comes from
  // format.ts, not from hard-coded copy.
  const allowed = /^(⟦[\w.]+⟧|[\d\s.,:;%·…()\-–—/]+|[\d.,]+ (bytes|KB|MB|GB|TB))$/;

  function offending(root: HTMLElement): string[] {
    const out: string[] = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node.textContent?.trim() ?? "";
      if (!text || node.parentElement?.closest("[data-user-data]")) continue;
      if (!allowed.test(text)) out.push(text);
    }
    return out;
  }

  it.each(["loading", "error", ...Object.keys(fixtures)])("%s", (name) => {
    mockResizeObserver();
    const { container } = renderPanel({ translate: keyT });
    if (name === "error") act(() => usePanelStore.getState().fail());
    const fixture = fixtures[name as keyof typeof fixtures];
    if (fixture) act(() => usePanelStore.getState().accept(fixture));
    expect(offending(container)).toEqual([]);
  });
});
