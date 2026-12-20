import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Translate } from "@/lib/i18n";
import type { AppsDto, PanelSnapshot, TopAppsDto } from "@/lib/ipc";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";
import { apps } from "@/test/top-apps-data";

let events: ReturnType<typeof captureListeners>;
let iconReply: (keys: string[]) => Record<string, string | null>;

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  events = captureListeners();
  mockResizeObserver();
  iconReply = (keys) => Object.fromEntries(keys.map((k) => [k, null]));
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === "get_app_icons") return iconReply((args as { keys: string[] }).keys);
    return null;
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

/** Every app has 3 processes, so every row is a disclosure button. */
function expandable(overrides: Partial<TopAppsDto> = {}): TopAppsDto {
  const a = apps(overrides);
  return {
    ...a,
    rows: a.rows.map((r) => ({
      ...r,
      processCount: 3,
      processes: [1, 2, 3].map((pid) => ({ pid, name: `${r.key}-${pid}`, memoryBytes: 1, cpuPct: 0 })),
    })),
  };
}

function snapshot(seq: number, dto: AppsDto, reasons: string[] = []): PanelSnapshot {
  const health = {
    verdict: reasons.length ? "strained" : "ok",
    sinceUnix: 1,
    reasons: reasons.map((dimension) => ({ dimension, appKey: null, culprits: [] })),
  } as unknown as PanelSnapshot["health"];
  return { ...fixtures["snapshot-ok"], seq, health, apps: dto };
}

const ready = (a: TopAppsDto): AppsDto => ({ status: "ready", ...a });
const accept = (s: PanelSnapshot) => act(() => usePanelStore.getState().accept(s));
const shown = () =>
  [...document.querySelectorAll("li[data-key]")].map((li) => li.getAttribute("data-key"));
const rowButton = (name: string) => screen.getByRole("button", { name });
const press = (key: string) => fireEvent.keyDown(document.activeElement ?? document.body, { key });

describe("switch (AC-9)", () => {
  it("changes the order; a pick survives snapshots; the home view resets it", async () => {
    renderPanel();
    accept(snapshot(1, ready(apps())));
    expect(shown()).toEqual(["a", "b", "c", "d", "e"]);
    fireEvent.click(screen.getByRole("radio", { name: "Processor" }));
    expect(shown()).toEqual(["h", "g", "f", "e", "d"]);
    accept(snapshot(2, ready(apps()), ["memory"]));
    expect(screen.getByRole("radio", { name: "Processor" })).toBeChecked();

    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    events.emit("panel:hidden", null);
    expect(screen.getByRole("radio", { name: "Memory" })).toBeChecked();
    accept(snapshot(3, ready(apps()), ["cpu", "memory"]));
    expect(screen.getByRole("radio", { name: "Processor" })).toBeChecked();
  });

  it("does not flip while focus is on the switch", () => {
    renderPanel();
    accept(snapshot(1, ready(apps())));
    const memory = screen.getByRole("radio", { name: "Memory" });
    act(() => memory.focus());
    accept(snapshot(2, ready(apps()), ["cpu"]));
    expect(memory).toBeChecked();
    act(() => memory.blur());
    expect(screen.getByRole("radio", { name: "Processor" })).toBeChecked();
  });
});

describe("rows (AC-9)", () => {
  it("one meter per app row; each button is named by its app", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    const list = screen.getByRole("list", { name: "Using the most" });
    expect(within(list).getAllByRole("meter")).toHaveLength(5);
    const names = within(list)
      .getAllByRole("button")
      .map((b) => b.textContent);
    expect(names).toEqual(["a", "b", "c", "d", "e"]);
    for (const name of names) expect(rowButton(name ?? "")).toHaveAccessibleName(name ?? "");
    expect(within(list).getByText("Other apps")).toBeInTheDocument();
    expect(within(list).getByText("macOS (system)")).toBeInTheDocument();
  });

  it("keys: Up/Down/Home/End move, Right expands, Left collapses, click toggles; one tab stop", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    const tabStops = screen.getAllByRole("button").filter((b) => b.closest("[data-nav-list]"));
    expect(tabStops.filter((b) => b.tabIndex === 0)).toHaveLength(1);
    act(() => rowButton("a").focus());
    press("ArrowDown");
    expect(document.activeElement).toBe(rowButton("b"));
    press("End");
    expect(document.activeElement).toBe(rowButton("e"));
    press("Home");
    expect(document.activeElement).toBe(rowButton("a"));
    press("ArrowUp");
    expect(document.activeElement).toBe(rowButton("a"));
    press("ArrowRight");
    expect(rowButton("a")).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("list", { name: "a processes" })).toBeVisible();
    press("ArrowLeft");
    expect(rowButton("a")).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(rowButton("a"));
    expect(rowButton("a")).toHaveAttribute("aria-expanded", "true");
    press("ArrowDown");
    expect(rowButton("b").tabIndex).toBe(0);
    expect(rowButton("a").tabIndex).toBe(-1);
  });

  it("with focus in the list, values change but not order; order catches up after blur", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    act(() => rowButton("c").focus());
    const next = expandable();
    next.memoryOrder = ["e", "d", "c", "b", "a", "f", "g", "h"];
    next.rows = next.rows.map((r) => (r.key === "a" ? { ...r, memoryBytes: 5 * 1024 * 1024 } : r));
    accept(snapshot(2, ready(next)));
    expect(shown()).toEqual(["a", "b", "c", "d", "e"]);
    expect(screen.getByText("5 MB")).toBeInTheDocument();
    expect(document.activeElement).toBe(rowButton("c"));
    act(() => rowButton("c").blur());
    expect(shown()).toEqual(["e", "d", "c", "b", "a"]);
  });

  it("keeps a frozen row that left the top 5 or the snapshot; then hands focus on", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    act(() => rowButton("b").focus());
    const next = expandable();
    next.rows = next.rows.filter((r) => r.key !== "b");
    next.memoryOrder = ["a", "c", "d", "e", "f", "g", "h"];
    accept(snapshot(2, ready(next)));
    expect(shown()).toEqual(["a", "b", "c", "d", "e"]);
    expect(document.activeElement).toBe(rowButton("b"));
    fireEvent.pointerEnter(rowButton("b"));
    // Focus leaves the window (relatedTarget null) while the pointer is out.
    fireEvent.pointerLeave(rowButton("b"));
    fireEvent.focusOut(rowButton("b"));
    expect(shown()).toEqual(["a", "c", "d", "e", "f"]);
    expect(document.activeElement).toBe(rowButton("c"));
  });

  it("a frozen row that leaves keeps its latest values, not those from the freeze's start", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    act(() => rowButton("a").focus());
    const changed = expandable();
    changed.rows = changed.rows.map((r) => (r.key === "b" ? { ...r, memoryBytes: 9 * 1024 * 1024 } : r));
    accept(snapshot(2, ready(changed)));
    expect(within(document.querySelector('li[data-key="b"]') as HTMLElement).getByText("9 MB")).toBeVisible();
    const gone = expandable();
    gone.rows = gone.rows.filter((r) => r.key !== "b");
    gone.memoryOrder = ["a", "c", "d", "e", "f", "g", "h"];
    accept(snapshot(3, ready(gone)));
    expect(shown()).toEqual(["a", "b", "c", "d", "e"]);
    expect(within(document.querySelector('li[data-key="b"]') as HTMLElement).getByText("9 MB")).toBeVisible();
  });

  it("no handoff when focus already left for an element outside the section", () => {
    const { container } = renderPanel();
    accept(snapshot(1, ready(expandable())));
    const outside = document.createElement("button");
    container.append(outside);
    act(() => rowButton("b").focus());
    act(() => outside.focus());
    act(() => outside.blur());
    const next = expandable();
    next.memoryOrder = ["a", "c", "d", "e", "f", "g", "h", "b"];
    accept(snapshot(2, ready(next)));
    expect(shown()).toEqual(["a", "c", "d", "e", "f"]);
    expect(container.querySelector(".apps-section")?.contains(document.activeElement)).toBe(false);
    expect(document.activeElement).not.toBe(document.body);
  });

  it("no handoff when focus went to body (a click on plain text) before the row dropped", () => {
    const { container } = renderPanel();
    accept(snapshot(1, ready(expandable())));
    act(() => rowButton("b").focus());
    act(() => rowButton("b").blur());
    expect(document.activeElement).toBe(document.body);
    const next = expandable();
    next.memoryOrder = ["a", "c", "d", "e", "f", "g", "h", "b"];
    accept(snapshot(2, ready(next)));
    expect(shown()).toEqual(["a", "c", "d", "e", "f"]);
    expect(container.querySelector(".apps-section")?.contains(document.activeElement)).toBe(false);
  });

  it("the pointer freezes the order too", () => {
    const { container } = renderPanel();
    accept(snapshot(1, ready(apps())));
    const section = container.querySelector(".apps-section") as HTMLElement;
    fireEvent.pointerEnter(section);
    const next = apps();
    next.memoryOrder = [...next.memoryOrder].reverse();
    accept(snapshot(2, ready(next)));
    expect(shown()).toEqual(["a", "b", "c", "d", "e"]);
    fireEvent.pointerLeave(section);
    expect(shown()).toEqual(["h", "g", "f", "e", "d"]);
  });
});

describe("states (AC-9)", () => {
  it.each([
    ["pending", "Measuring apps…"],
    ["unavailable", "Couldn't list the apps right now."],
  ] as const)("%s", (status, text) => {
    renderPanel();
    accept(snapshot(1, { status }));
    expect(screen.getByText(text)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Memory" })).toBeInTheDocument();
  });

  it("no hard-coded user text", () => {
    const keyT: Translate = (key) => `⟦${key}⟧`;
    const { container } = renderPanel({ translate: keyT });
    accept({ ...fixtures["snapshot-apps-cpu"], seq: 99 });
    const section = container.querySelector(".apps-section") as HTMLElement;
    const walker = document.createTreeWalker(section, NodeFilter.SHOW_TEXT);
    const bad: string[] = [];
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const text = n.textContent?.trim() ?? "";
      if (!text || n.parentElement?.closest("[data-user-data]")) continue;
      if (!/^(⟦[\w.]+⟧|[\d\s.,:;%·…()\-–—/]+(MB|GB)?)$/.test(text)) bad.push(text);
    }
    expect(bad).toEqual([]);
  });
});

describe("icons (AC-9)", () => {
  const calls = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "get_app_icons");

  it("asks once per key, both orders in one call, and again for a missing key", async () => {
    iconReply = (keys) =>
      Object.fromEntries(keys.filter((k) => k !== "b").map((k) => [k, `data:image/png;base64,${k}`]));
    renderPanel();
    const a = apps();
    a.rows = a.rows.map((r) => (r.key === "h" ? { ...r, hasIcon: false } : r));
    accept(snapshot(1, ready(a)));
    await vi.waitFor(() => expect(calls()).toHaveLength(1));
    expect(calls()[0]?.[1]).toEqual({ keys: ["a", "b", "c", "d", "e", "g", "f"] });
    await vi.waitFor(() =>
      expect(document.querySelector('li[data-key="a"] img')).toHaveAttribute(
        "src",
        "data:image/png;base64,a",
      ),
    );
    expect(document.querySelector('li[data-key="h"] img')).toBeNull();
    accept(snapshot(2, ready(a)));
    await vi.waitFor(() => expect(calls()).toHaveLength(2));
    expect(calls()[1]?.[1]).toEqual({ keys: ["b"] });
  });

  it("a row without a bundle shows the glyph, a pending icon an empty slot", () => {
    vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
    renderPanel();
    const a = apps();
    a.rows = a.rows.map((r) => (r.key === "a" ? { ...r, hasIcon: false } : r));
    accept(snapshot(1, ready(a)));
    expect(document.querySelector('li[data-key="a"] svg.apps-glyph')).not.toBeNull();
    const slot = document.querySelector('li[data-key="b"] .apps-icon');
    expect(slot?.tagName).toBe("SPAN");
  });
});
