import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Translate } from "@/lib/i18n";
import type { AppsDto, PanelSnapshot, TopAppsDto } from "@/lib/ipc";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";
import { apps } from "@/test/top-apps-data";

let events: ReturnType<typeof captureListeners>;
let iconReply: (keys: string[]) => Record<string, string | null>;

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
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
/** The list of one card, named by its title ("Memory" or "Processor"). */
const card = (name: "Memory" | "Processor") => screen.getByRole("list", { name });
const section = (name: "Memory" | "Processor") => card(name).closest(".apps-section") as HTMLElement;
const shown = (name: "Memory" | "Processor" = "Memory") =>
  [...card(name).querySelectorAll(":scope > li[data-key]")].map((li) => li.getAttribute("data-key"));
const rowButton = (name: string, where: "Memory" | "Processor" = "Memory") =>
  within(card(where)).getByRole("button", { name });
const rowItem = (key: string, where: "Memory" | "Processor") =>
  card(where).querySelector(`:scope > li[data-key="${key}"]`) as HTMLElement;
const press = (key: string) => fireEvent.keyDown(document.activeElement ?? document.body, { key });

describe("two cards (SPEC-0025 §3.2)", () => {
  it("Memory then Processor, each a titled section with its own order; no switch", () => {
    renderPanel();
    accept(snapshot(1, ready(apps())));
    const titles = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(titles.indexOf("Memory")).toBeGreaterThanOrEqual(0);
    expect(titles.indexOf("Processor")).toBeGreaterThan(titles.indexOf("Memory"));
    expect(screen.getByRole("region", { name: "Memory" })).toContainElement(card("Memory"));
    expect(screen.getByRole("region", { name: "Processor" })).toContainElement(card("Processor"));
    expect(shown("Memory")).toEqual(["a", "b", "c", "d", "e"]);
    expect(shown("Processor")).toEqual(["h", "g", "f", "e", "d"]);
    expect(screen.queryByRole("radio")).toBeNull();
    expect(screen.queryByRole("radiogroup")).toBeNull();
    expect(document.querySelector("[data-apps-switch]")).toBeNull();
  });

  it("the cards keep their order whatever the verdict's reasons", () => {
    renderPanel();
    accept(snapshot(1, ready(apps()), ["cpu"]));
    expect(shown("Memory")).toEqual(["a", "b", "c", "d", "e"]);
    expect(shown("Processor")).toEqual(["h", "g", "f", "e", "d"]);
    const titles = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(titles.indexOf("Processor")).toBeGreaterThan(titles.indexOf("Memory"));
  });

  it("each card has one tab stop; expansion is per card", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    for (const name of ["Memory", "Processor"] as const) {
      const stops = within(card(name))
        .getAllByRole("button")
        .filter((b) => b.tabIndex === 0);
      expect(stops).toHaveLength(1);
    }
    fireEvent.click(rowButton("d", "Memory"));
    expect(rowButton("d", "Memory")).toHaveAttribute("aria-expanded", "true");
    expect(rowButton("d", "Processor")).toHaveAttribute("aria-expanded", "false");
  });

  it("the home view resets expansion in both cards", async () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    fireEvent.click(rowButton("a", "Memory"));
    fireEvent.click(rowButton("h", "Processor"));
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    events.emit("panel:hidden", null);
    expect(rowButton("a", "Memory")).toHaveAttribute("aria-expanded", "false");
    expect(rowButton("h", "Processor")).toHaveAttribute("aria-expanded", "false");
  });

  it("a freeze in one card does not freeze the other (rule 8)", () => {
    renderPanel();
    accept(snapshot(1, ready(apps())));
    fireEvent.pointerEnter(section("Memory"));
    const next = apps();
    next.memoryOrder = [...next.memoryOrder].reverse();
    next.cpuOrder = [...next.cpuOrder].reverse();
    accept(snapshot(2, ready(next)));
    expect(shown("Memory")).toEqual(["a", "b", "c", "d", "e"]);
    expect(shown("Processor")).toEqual(["a", "b", "c", "d", "e"]);
    fireEvent.pointerLeave(section("Memory"));
    expect(shown("Memory")).toEqual(["h", "g", "f", "e", "d"]);
  });
});

describe("rows (AC-9)", () => {
  it("one meter per app row; each button is named by its app", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    const list = card("Memory");
    expect(within(list).getAllByRole("meter")).toHaveLength(5);
    const names = within(list)
      .getAllByRole("button")
      .map((b) => b.textContent);
    expect(names).toEqual(["a", "b", "c", "d", "e"]);
    for (const name of names) expect(rowButton(name ?? "")).toHaveAccessibleName(name ?? "");
    expect(within(list).getByText("Other apps")).toBeInTheDocument();
    expect(within(list).getByText("macOS (system)")).toBeInTheDocument();
    expect(within(card("Processor")).getAllByRole("meter")).toHaveLength(5);
    expect(within(card("Processor")).getByText("Other apps")).toBeInTheDocument();
  });

  it("keys: Up/Down/Home/End move, Right expands, Left collapses, click toggles; one tab stop", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    const tabStops = within(card("Memory")).getAllByRole("button");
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

  it("arrow keys stay inside one card", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    act(() => rowButton("e", "Memory").focus());
    press("ArrowDown");
    expect(document.activeElement).toBe(rowButton("e", "Memory"));
    act(() => rowButton("d", "Processor").focus());
    press("ArrowUp");
    expect(document.activeElement).toBe(rowButton("e", "Processor"));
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
    expect(within(card("Memory")).getByText("5 MB")).toBeInTheDocument();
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
    expect(within(rowItem("b", "Memory")).getByText("9 MB")).toBeVisible();
    const gone = expandable();
    gone.rows = gone.rows.filter((r) => r.key !== "b");
    gone.memoryOrder = ["a", "c", "d", "e", "f", "g", "h"];
    accept(snapshot(3, ready(gone)));
    expect(shown()).toEqual(["a", "b", "c", "d", "e"]);
    expect(within(rowItem("b", "Memory")).getByText("9 MB")).toBeVisible();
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
    expect(section("Memory").contains(document.activeElement)).toBe(false);
    expect(document.activeElement).not.toBe(document.body);
  });

  it("no handoff when focus went to body (a click on plain text) before the row dropped", () => {
    renderPanel();
    accept(snapshot(1, ready(expandable())));
    act(() => rowButton("b").focus());
    act(() => rowButton("b").blur());
    expect(document.activeElement).toBe(document.body);
    const next = expandable();
    next.memoryOrder = ["a", "c", "d", "e", "f", "g", "h", "b"];
    accept(snapshot(2, ready(next)));
    expect(shown()).toEqual(["a", "c", "d", "e", "f"]);
    expect(section("Memory").contains(document.activeElement)).toBe(false);
  });

  it("the pointer freezes the order too", () => {
    renderPanel();
    accept(snapshot(1, ready(apps())));
    fireEvent.pointerEnter(section("Memory"));
    const next = apps();
    next.memoryOrder = [...next.memoryOrder].reverse();
    accept(snapshot(2, ready(next)));
    expect(shown()).toEqual(["a", "b", "c", "d", "e"]);
    fireEvent.pointerLeave(section("Memory"));
    expect(shown()).toEqual(["h", "g", "f", "e", "d"]);
  });
});

describe("quit in two cards (SPEC-0014, SPEC-0025 §3.2)", () => {
  /** "d" and "e" are in both cards; "d" can quit. */
  const quittable = () => {
    const a = apps();
    a.rows = a.rows.map((r) => (r.key === "d" ? { ...r, canQuit: true } : r));
    return a;
  };

  it("the confirmation opens only in the card where it was opened; focus goes and comes back there", () => {
    renderPanel();
    accept(snapshot(1, ready(quittable())));
    fireEvent.click(rowButton("d", "Memory"));
    fireEvent.click(rowButton("d", "Processor"));
    const trigger = within(rowItem("d", "Memory")).getByRole("button", { name: "Quit d" });
    fireEvent.click(trigger);
    const memory = rowItem("d", "Memory");
    const cpu = rowItem("d", "Processor");
    expect(within(memory).getByRole("group", { name: "Quit d?" })).toBeInTheDocument();
    expect(within(cpu).queryByRole("group", { name: "Quit d?" })).toBeNull();
    expect(within(cpu).queryByRole("button", { name: "Cancel" })).toBeNull();
    // The other card offers no second trigger while the flow runs.
    expect(within(cpu).queryByRole("button", { name: "Quit d" })).toBeNull();
    const cancel = within(memory).getByRole("button", { name: "Cancel" });
    expect(document.activeElement).toBe(cancel);
    fireEvent.click(cancel);
    expect(within(memory).queryByRole("group", { name: "Quit d?" })).toBeNull();
    expect(document.activeElement).toBe(within(memory).getByRole("button", { name: "Quit d" }));
    expect(within(cpu).getByRole("button", { name: "Quit d" })).toBeInTheDocument();
  });

  it("the hover shortcut opens the confirmation in its own card and expands only that row", () => {
    renderPanel();
    accept(snapshot(1, ready(quittable())));
    const hover = rowItem("d", "Processor").querySelector(".quit-hover") as HTMLElement;
    expect(hover).toHaveAttribute("aria-hidden", "true");
    fireEvent.click(hover);
    expect(rowButton("d", "Processor")).toHaveAttribute("aria-expanded", "true");
    expect(rowButton("d", "Memory")).toHaveAttribute("aria-expanded", "false");
    expect(within(rowItem("d", "Processor")).getByRole("group", { name: "Quit d?" })).toBeInTheDocument();
    expect(rowItem("d", "Memory").querySelector(".quit-confirm")).toBeNull();
    expect(rowItem("d", "Memory").querySelector(".quit-hover")).toBeNull();
  });
});

describe("states (AC-9)", () => {
  it.each([
    ["pending", "Measuring apps…"],
    ["unavailable", "Couldn't list the apps right now."],
  ] as const)("%s", (status, text) => {
    renderPanel();
    accept(snapshot(1, { status }));
    expect(screen.getAllByText(text)).toHaveLength(2);
    expect(screen.getByRole("heading", { name: "Memory" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Processor" })).toBeInTheDocument();
  });

  it("no hard-coded user text", () => {
    const keyT: Translate = (key) => `⟦${key}⟧`;
    const { container } = renderPanel({ translate: keyT });
    accept({ ...fixtures["snapshot-apps-cpu"], seq: 99 });
    const sections = [...container.querySelectorAll<HTMLElement>(".apps-section")];
    expect(sections).toHaveLength(2);
    const bad: string[] = [];
    for (const section of sections) {
      const walker = document.createTreeWalker(section, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        const text = n.textContent?.trim() ?? "";
        if (!text || n.parentElement?.closest("[data-user-data]")) continue;
        if (!/^(⟦[\w.]+⟧|[\d\s.,:;%·…()\-–—/]+(MB|GB)?)$/.test(text)) bad.push(text);
      }
    }
    expect(bad).toEqual([]);
    expect(screen.getByRole("heading", { name: "⟦apps.title.memory⟧" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "⟦apps.title.cpu⟧" })).toBeInTheDocument();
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
      expect(rowItem("a", "Memory").querySelector("img")).toHaveAttribute(
        "src",
        "data:image/png;base64,a",
      ),
    );
    expect(rowItem("h", "Processor").querySelector("img")).toBeNull();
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
    expect(rowItem("a", "Memory").querySelector("svg.apps-glyph")).not.toBeNull();
    const slot = rowItem("b", "Memory").querySelector(".apps-icon");
    expect(slot?.tagName).toBe("SPAN");
  });
});
