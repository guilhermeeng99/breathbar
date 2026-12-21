import { fireEvent, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AppRowDto } from "@/lib/ipc";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { resetSettingsStore } from "@/stores/settings-store";
import { mockMute, seedMuted } from "@/test/mute-data";
import { accept, card, quittable, readyApps, rowIn, snapshotWith } from "@/test/quit-data";
import { captureListeners, renderPanel } from "@/test/render-panel";
import { mockResizeObserver } from "@/test/resize-observer";
import { apps, MB, row } from "@/test/top-apps-data";

/**
 * SPEC-0015 AC-11 (rule 9 and the expanded region, shared with SPEC-0014):
 * every app row expands; the region holds actions (canQuit) → processes
 * (≥ 2) → mute toggle (always, outside the actions group).
 */
const procs = (key: string) => [1, 2].map((pid) => ({ pid, name: `${key}-${pid}`, memoryBytes: MB, cpuPct: 0 }));

const ROWS: AppRowDto[] = [
  quittable("q2", { processCount: 2, processes: procs("q2") }),
  quittable("q1"),
  row("d2", 100 * MB, 1, { processCount: 2, processes: procs("d2") }),
  row("d1", 100 * MB, 1),
];

// SPEC-0025: these rows are in both cards; the tests drive the Memory card.
const li = (key: string) => rowIn("memory", key);
const mem = () => within(card("memory"));
const region = (key: string) => li(key).querySelector(".apps-region") as HTMLElement;

/** What a region holds, in order. */
function parts(key: string): string[] {
  return [...region(key).children].map((c) => {
    if (c.getAttribute("role") === "group") return "actions";
    if (c.tagName === "UL") return "processes";
    if (c.classList.contains("mute-toggle")) return "toggle";
    return c.tagName;
  });
}

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
  captureListeners();
  mockResizeObserver();
  mockMute(async () => null);
});

afterEach(() => resetSettingsStore());

describe("app rows (SPEC-0015 AC-11)", () => {
  it("every app row is a disclosure in both cards; the aggregate rows are not", () => {
    renderPanel();
    accept(snapshotWith(1, { status: "ready", ...apps() }));
    for (const dim of ["memory", "cpu"] as const) {
      const c = card(dim);
      // Memory falls and CPU rises with the letter: each card has its own top 5.
      const keys = dim === "memory" ? "abcde" : "hgfed";
      for (const key of keys) {
        expect(within(c).getByRole("button", { name: key })).toHaveAttribute("aria-expanded", "false");
      }
      for (const kind of ["others", "system"]) {
        const agg = c.querySelector(`.apps-row--${kind}`) as HTMLElement;
        expect(agg.querySelector("button, [aria-expanded]")).toBeNull();
      }
    }
  });

  it("the four region combinations, in order", () => {
    seedMuted([]);
    renderPanel();
    accept(snapshotWith(1, readyApps(ROWS)));
    for (const r of ROWS) fireEvent.click(mem().getByRole("button", { name: r.key }));
    expect(parts("q2")).toEqual(["actions", "processes", "toggle"]);
    expect(parts("q1")).toEqual(["actions", "toggle"]);
    expect(parts("d2")).toEqual(["processes", "toggle"]);
    expect(parts("d1")).toEqual(["toggle"]);
    // The toggle is outside the "q1 actions" group.
    const group = within(li("q1")).getByRole("group", { name: "q1 actions" });
    expect(within(group).queryByRole("switch")).toBeNull();
    // aria-controls names the whole region.
    const button = mem().getByRole("button", { name: "d1" });
    expect(document.getElementById(button.getAttribute("aria-controls") ?? "")).toBe(region("d1"));
  });

  it("focus order: row button → quit control → mute switch → next row button", () => {
    seedMuted([]);
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a"), row("b", 100 * MB, 1)])));
    fireEvent.click(mem().getByRole("button", { name: "a" }));
    const list = card("memory").querySelector("[data-nav-list]") as HTMLElement;
    const focusables = [...list.querySelectorAll<HTMLElement>("button, input")].filter(
      (el) => !el.closest("[hidden]") && el.getAttribute("aria-hidden") !== "true",
    );
    const names = focusables.map((el) => el.getAttribute("aria-label") ?? el.closest("label")?.textContent ?? el.textContent);
    expect(names).toEqual(["a", "Quit a", "Don't notify me about this app", "b"]);
    // The switch is a native checkbox and a normal Tab stop, not a row for Up/Down.
    const box = within(li("a")).getByRole("switch");
    expect(box).toHaveAttribute("type", "checkbox");
    expect(box.tabIndex).toBe(0);
    expect(box.hasAttribute("data-nav-item")).toBe(false);
  });
});
