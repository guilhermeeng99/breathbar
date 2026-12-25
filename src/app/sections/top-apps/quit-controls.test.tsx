import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { accept, card, mockQuit, quittable, readyApps, rowIn, snapshotWith } from "@/test/quit-data";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, renderPanel } from "@/test/render-panel";
import { apps, row } from "@/test/top-apps-data";

let events: ReturnType<typeof captureListeners>;
let quitCalls: ReturnType<typeof mockQuit>;

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
  events = captureListeners();
  mockResizeObserver();
  quitCalls = mockQuit(async () => "sent");
});

// SPEC-0025: every app is in both cards here; most tests drive the Memory card.
const li = (key: string) => rowIn("memory", key);
const rowButton = (name: string) => within(card("memory")).getByRole("button", { name });
const hover = (key: string) => li(key).querySelector<HTMLButtonElement>(".quit-hover");
const status = (key: string) => within(li(key)).getByRole("status");
const invoked = (cmd: string) => vi.mocked(invoke).mock.calls.some(([c]) => c === cmd);

/** Expands row `key` and opens its confirmation from the action bar. */
function openConfirm(key: string) {
  fireEvent.click(rowButton(key));
  fireEvent.click(rowButton(`Quit ${key}`));
}

describe("quit controls (SPEC-0014 AC-9)", () => {
  it("none on denied, Other apps and system rows; the hover button is pointer-only", () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a"), row("finder", 1, 0)])));
    expect(hover("finder")).toBeNull();
    // SPEC-0015 §3.8: a one-process row without canQuit expands to the toggle only.
    fireEvent.click(rowButton("finder"));
    const region = li("finder").querySelector(".apps-region") as HTMLElement;
    expect(within(region).queryByRole("group")).toBeNull();
    expect(within(region).queryAllByRole("button")).toEqual([]);
    expect(within(region).getByRole("switch", { name: "Don't notify me about this app" })).toBeVisible();
    for (const kind of ["others", "system"]) {
      // The two app cards' rows (Storage's "Outros" shares the look, SPEC-0025).
      expect(document.querySelectorAll(`.apps-section .apps-row--${kind}`)).toHaveLength(2);
      expect(document.querySelector(`.apps-row--${kind} button`)).toBeNull();
    }
    const h = hover("a");
    expect(h).toHaveAttribute("aria-hidden", "true");
    expect(h?.tabIndex).toBe(-1);
  });

  it("a one-process quittable row is expandable; the action bar comes before the processes", () => {
    renderPanel();
    const procs = [1, 2].map((pid) => ({ pid, name: `b-${pid}`, memoryBytes: 1, cpuPct: 0 }));
    accept(snapshotWith(1, readyApps([quittable("a"), quittable("b", { processCount: 2, processes: procs })])));
    fireEvent.click(rowButton("a"));
    expect(rowButton("a")).toHaveAttribute("aria-expanded", "true");
    expect(within(li("a")).getByRole("group", { name: "a actions" })).toBeVisible();
    fireEvent.click(rowButton("b"));
    const region = li("b").querySelector(".apps-region") as HTMLElement;
    const order = [...region.children].map((c) => c.getAttribute("role") ?? c.tagName);
    // SPEC-0015 §3.8: the mute toggle comes last, outside the actions group.
    expect(order).toEqual(["group", "UL", "DIV"]);
  });

  it("opening focuses Cancel; Enter there cancels with no invoke; Esc cancels and keeps the panel", () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    openConfirm("a");
    const cancel = rowButton("Cancel");
    expect(document.activeElement).toBe(cancel);
    expect(within(li("a")).getByRole("group", { name: "Quit a?" })).toHaveAccessibleDescription(
      /The app will close normally/,
    );
    // Enter on a focused button activates it: a click.
    fireEvent.click(document.activeElement as HTMLElement);
    expect(quitCalls()).toHaveLength(0);
    expect(document.activeElement).toBe(rowButton("Quit a"));

    fireEvent.click(rowButton("Quit a"));
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Escape" });
    expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
    expect(invoked("hide_panel")).toBe(false);
    expect(document.activeElement).toBe(rowButton("Quit a"));
    // A second Esc closes the panel.
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Escape" });
    expect(invoked("hide_panel")).toBe(true);
  });

  it("the hover button expands the row and opens the confirmation", () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    fireEvent.click(hover("a") as HTMLButtonElement);
    expect(rowButton("a")).toHaveAttribute("aria-expanded", "true");
    expect(document.activeElement).toBe(rowButton("Cancel"));
  });

  it("a double click on Quit sends one quit_app with only key and force", async () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    openConfirm("a");
    const ok = within(li("a")).getAllByRole("button", { name: "Quit" })[0] as HTMLElement;
    fireEvent.click(ok);
    fireEvent.click(ok);
    expect(quitCalls()).toEqual([["quit_app", { key: "a", force: false }]]);
    await vi.waitFor(() => expect(status("a")).toHaveTextContent("Quitting…"));
  });

  it("lists the via_extra processes of an app row and every process of an own row", () => {
    renderPanel();
    const git = { pid: 682, name: "git", memoryBytes: 1, cpuPct: 0 };
    const node = [670, 671, 672].map((pid) => ({ pid, name: "node", memoryBytes: 1, cpuPct: 0 }));
    accept(
      snapshotWith(
        1,
        readyApps([
          quittable("electron", { quitExtra: [git], quitExtraCount: 1 }),
          quittable("node", { ownRow: true, quitAsksApp: false, processCount: 3, processes: node }),
        ]),
      ),
    );
    openConfirm("electron");
    const e = within(li("electron"));
    expect(e.getByText(/The app will close normally/)).toBeInTheDocument();
    expect(e.getByText("Breathbar will ask this process to end:")).toBeInTheDocument();
    expect(e.getByText("git (process 682)")).toBeInTheDocument();
    openConfirm("node");
    const n = within(li("node"));
    expect(n.getByText("Breathbar will ask these 3 processes to end:")).toBeInTheDocument();
    expect(n.getByText("node (process 671)")).toBeInTheDocument();
    expect(n.queryByText(/close normally/)).toBeNull();
  });

  // Xcode closed, its toolchain git run from a terminal: no app window will ask.
  it("lists every process of an app row that has no app process to ask", () => {
    renderPanel();
    const git = [700, 701].map((pid) => ({ pid, name: "git", memoryBytes: 1, cpuPct: 0 }));
    accept(snapshotWith(1, readyApps([quittable("xcode", { quitAsksApp: false, processCount: 2, processes: git })])));
    openConfirm("xcode");
    const x = within(li("xcode"));
    expect(x.queryByText(/close normally/)).toBeNull();
    expect(x.getByText("Breathbar will ask these 2 processes to end:")).toBeInTheDocument();
    expect(x.getByText("git (process 701)")).toBeInTheDocument();
  });

  it("a row with no app process never talks about a save window", () => {
    renderPanel();
    accept(
      snapshotWith(
        1,
        readyApps([
          quittable("s", { quit: "stillRunning" }),
          quittable("xcode", { quit: "stillRunning", quitAsksApp: false }),
        ]),
      ),
    );
    expect(within(li("s")).getByText(/answer in its window/)).toBeInTheDocument();
    expect(within(li("xcode")).queryByText(/answer in its window/)).toBeNull();
    expect(within(li("xcode")).getByText("Some processes of xcode are still running.")).toBeInTheDocument();
  });

  it("force is offered only in stillRunning/failed and sends force: true after its own confirmation", () => {
    renderPanel();
    accept(
      snapshotWith(
        1,
        readyApps([
          quittable("q", { quit: "quitting" }),
          quittable("s", { quit: "stillRunning" }),
          quittable("f", { quit: "failed" }),
          quittable("g", { quit: "forcing" }),
        ]),
      ),
    );
    for (const key of ["q", "g"]) {
      fireEvent.click(rowButton(key));
      expect(within(li(key)).queryByRole("button", { name: "Force quit…" })).toBeNull();
    }
    expect(status("q")).toHaveTextContent("Quitting…");
    expect(status("g")).toHaveTextContent("Ending…");
    expect(status("f")).toHaveTextContent("Couldn't end f. Try Activity Monitor.");
    expect(status("s")).toHaveTextContent("s is still open.");
    fireEvent.click(rowButton("f"));
    expect(within(li("f")).getByRole("button", { name: "Force quit…" })).toBeVisible();
    expect(within(li("f")).queryByRole("button", { name: "Keep open" })).toBeNull();
    fireEvent.click(rowButton("s"));
    fireEvent.click(within(li("s")).getByRole("button", { name: "Force quit…" }));
    const group = within(li("s")).getByRole("group", { name: "Force s to quit?" });
    expect(group).toHaveAccessibleDescription("Anything unsaved in it will be lost.");
    expect(document.activeElement).toBe(within(group).getByRole("button", { name: "Cancel" }));
    const force = within(group).getByRole("button", { name: "Force quit" });
    expect(force).toHaveClass("bb-button--danger");
    fireEvent.click(force);
    expect(quitCalls()).toEqual([["quit_app", { key: "s", force: true }]]);
  });

  // Code review fix: the row still carries stillRunning after the force resolves.
  it("a sent force reads Ending… with no force offer until a snapshot carries the new phase", async () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("s", { quit: "stillRunning" })])));
    fireEvent.click(rowButton("s"));
    fireEvent.click(within(li("s")).getByRole("button", { name: "Force quit…" }));
    fireEvent.click(within(li("s")).getByRole("button", { name: "Force quit" }));
    await vi.waitFor(() => expect(status("s")).toHaveTextContent("Ending…"));
    accept(snapshotWith(2, readyApps([quittable("s", { quit: "stillRunning" })])));
    expect(status("s")).toHaveTextContent("Ending…");
    expect(within(li("s")).queryByRole("button", { name: "Force quit…" })).toBeNull();
    accept(snapshotWith(3, readyApps([quittable("s", { quit: "forcing" })])));
    expect(status("s")).toHaveTextContent("Ending…");
    accept(snapshotWith(4, readyApps([quittable("s", { quit: "failed" })])));
    expect(within(li("s")).getByRole("button", { name: "Force quit…" })).toBeVisible();
    expect(quitCalls()).toHaveLength(1);
  });

  it("Keep open hides the force offer until the panel hides", async () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("s", { quit: "stillRunning" })])));
    fireEvent.click(rowButton("s"));
    fireEvent.click(within(li("s")).getByRole("button", { name: "Keep open" }));
    expect(within(li("s")).queryByRole("button", { name: "Force quit…" })).toBeNull();
    expect(within(li("s")).getByRole("button", { name: "Quit s" })).toBeVisible();
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    events.emit("panel:hidden", null);
    fireEvent.click(rowButton("s"));
    expect(within(li("s")).getByRole("button", { name: "Force quit…" })).toBeVisible();
  });

  it("the home-view reset clears an open confirmation", async () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    openConfirm("a");
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    events.emit("panel:hidden", null);
    fireEvent.click(rowButton("a"));
    expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
    expect(rowButton("Quit a")).toBeVisible();
  });

  it("errors show one line and the row returns to idle", async () => {
    quitCalls = mockQuit(async () => {
      throw "notOwned";
    });
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    openConfirm("a");
    fireEvent.click(within(li("a")).getAllByRole("button", { name: "Quit" })[0] as HTMLElement);
    await vi.waitFor(() =>
      expect(status("a")).toHaveTextContent("This app belongs to another user of this Mac."),
    );
    expect(rowButton("Quit a")).toBeVisible();
    expect(document.activeElement).toBe(rowButton("Quit a"));
  });

  // Homebrew's Python run from a terminal: macOS has no app to ask (AC-21).
  it("a row with no app says to quit again, and only then lists its processes", async () => {
    quitCalls = mockQuit(async () => {
      throw "noApp";
    });
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("python")])));
    openConfirm("python");
    const p = within(li("python"));
    expect(p.getByText(/The app will close normally/)).toBeInTheDocument();
    fireEvent.click(p.getAllByRole("button", { name: "Quit" })[0] as HTMLElement);
    await vi.waitFor(() =>
      expect(status("python")).toHaveTextContent(
        "python has no open app to answer. Use Quit again to see the processes that will end.",
      ),
    );
    // The next snapshot has the list, but the confirmation stays closed: the
    // second click of a double click must not send it.
    const processes = [20, 21].map((pid) => ({ pid, name: "Python", memoryBytes: 1, cpuPct: 0 }));
    accept(snapshotWith(2, readyApps([quittable("python", { quitAsksApp: false, processCount: 2, processes })])));
    expect(p.queryByRole("button", { name: "Cancel" })).toBeNull();
    expect(quitCalls()).toHaveLength(1);
    fireEvent.click(rowButton("Quit python"));
    expect(p.queryByText(/close normally/)).toBeNull();
    expect(p.getByText("Breathbar will ask these 2 processes to end:")).toBeInTheDocument();
    expect(p.getByText("Python (process 21)")).toBeInTheDocument();
    expect(document.activeElement).toBe(p.getByRole("button", { name: "Cancel" }));
    expect(status("python")).toBeEmptyDOMElement();
  });

  it.each(["done", "missing"] as const)(
    "focus stays in the row while the app exits; the status reads closed once (%s)",
    async (end) => {
      renderPanel();
      accept(snapshotWith(1, readyApps([quittable("a"), quittable("b")])));
      openConfirm("a");
      fireEvent.click(within(li("a")).getAllByRole("button", { name: "Quit" })[0] as HTMLElement);
      await vi.waitFor(() => expect(status("a")).toHaveTextContent("Quitting…"));
      expect(document.activeElement).toBe(rowButton("a"));
      accept(snapshotWith(2, readyApps([quittable("a", { quit: "quitting" }), quittable("b")])));
      expect(status("a")).toHaveTextContent("Quitting…");
      const last =
        end === "done"
          ? readyApps([quittable("a", { quit: "done", canQuit: false }), quittable("b")])
          : readyApps([quittable("b")]);
      accept(snapshotWith(3, last));
      expect(li("a")).not.toBeNull();
      expect(status("a")).toHaveTextContent("a has closed.");
      expect(document.activeElement).toBe(rowButton("a"));
      expect(hover("a")).toBeNull();
      expect(within(li("a")).queryByRole("button", { name: "Quit a" })).toBeNull();
      act(() => rowButton("a").blur());
    },
  );

  // SPEC-0032 §3.9: near the clock it can be in the row of the app that started it.
  it("a row that left the panel and still runs has not closed", async () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a"), quittable("b")])));
    openConfirm("a");
    fireEvent.click(within(li("a")).getAllByRole("button", { name: "Quit" })[0] as HTMLElement);
    await vi.waitFor(() => expect(status("a")).toHaveTextContent("Quitting…"));
    accept(snapshotWith(2, readyApps([quittable("a", { quit: "quitting" }), quittable("b")])));
    accept(snapshotWith(3, readyApps([quittable("b")], ["a"])));
    expect(status("a")).toHaveTextContent("Some processes of a are still running.");
    expect(within(li("a")).queryByRole("button", { name: "Force quit…" })).toBeNull();
    accept(snapshotWith(4, readyApps([quittable("b")])));
    expect(status("a")).toHaveTextContent("a has closed.");
    act(() => rowButton("a").blur());
  });

  it("the same app in both cards: the confirmation opens only in the card it was opened from", () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    const mem = within(card("memory"));
    const cpu = within(card("cpu"));
    // Both rows expanded, so a stray control in the Memory card would be visible.
    fireEvent.click(mem.getByRole("button", { name: "a" }));
    fireEvent.click(cpu.getByRole("button", { name: "a" }));
    expect(mem.getByRole("button", { name: "Quit a" })).toBeVisible();
    fireEvent.click(cpu.getByRole("button", { name: "Quit a" }));
    const cancel = cpu.getByRole("button", { name: "Cancel" });
    expect(document.activeElement).toBe(cancel);
    expect(cpu.getByRole("group", { name: "Quit a?" })).toBeInTheDocument();
    // The Memory card shows neither the confirmation nor a second trigger or hover button.
    expect(mem.queryByRole("group", { name: "Quit a?" })).toBeNull();
    expect(mem.queryByRole("button", { name: "Cancel" })).toBeNull();
    expect(mem.queryByRole("button", { name: "Quit a" })).toBeNull();
    expect(rowIn("memory", "a").querySelector(".quit-hover")).toBeNull();
    // Cancel hands focus back to the trigger in the same card.
    fireEvent.click(cancel);
    expect(document.activeElement).toBe(cpu.getByRole("button", { name: "Quit a" }));
    expect(mem.getByRole("button", { name: "Quit a" })).toBeVisible();
  });

  // Review fix: a phase from Rust with no local entry (e.g. after a hide) once
  // showed only in the Memory card, so an app in the Processor card alone lost
  // its status line and force offer.
  it("a Rust-only phase shows in the Processor card when the app is not in the Memory card", () => {
    renderPanel();
    const rows = [..."abcde"].map((k) => quittable(k)).concat(quittable("s", { quit: "stillRunning" }));
    accept(snapshotWith(1, { status: "ready", ...apps({ rows, memoryOrder: [..."abcdes"], cpuOrder: ["s", ..."abcde"] }) }));
    expect(rowIn("memory", "s")).toBeNull();
    const cpu = rowIn("cpu", "s");
    expect(within(cpu).getByRole("status")).toHaveTextContent("s is still open.");
    fireEvent.click(within(card("cpu")).getByRole("button", { name: "s" }));
    expect(within(cpu).getByRole("button", { name: "Force quit…" })).toBeVisible();
    fireEvent.click(within(cpu).getByRole("button", { name: "Force quit…" }));
    expect(within(cpu).getByRole("group", { name: "Force s to quit?" })).toBeInTheDocument();
  });

  it("a Rust-only phase shows once, in the Memory card, when the app is in both", () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("s", { quit: "stillRunning" })])));
    expect(within(rowIn("memory", "s")).getByRole("status")).toHaveTextContent("s is still open.");
    expect(within(rowIn("cpu", "s")).getByRole("status")).toHaveTextContent("");
    fireEvent.click(within(card("cpu")).getByRole("button", { name: "s" }));
    expect(within(rowIn("cpu", "s")).queryByRole("button", { name: "Force quit…" })).toBeNull();
  });

  it("the hover button in the Processor card opens the confirmation there", () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    fireEvent.click(rowIn("cpu", "a").querySelector(".quit-hover") as HTMLButtonElement);
    const cpu = within(card("cpu"));
    expect(cpu.getByRole("button", { name: "a" })).toHaveAttribute("aria-expanded", "true");
    expect(within(card("memory")).getByRole("button", { name: "a" })).toHaveAttribute("aria-expanded", "false");
    expect(document.activeElement).toBe(cpu.getByRole("button", { name: "Cancel" }));
  });

  it("the status line speaks only in the card that sent the quit", async () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    const cpu = within(card("cpu"));
    fireEvent.click(cpu.getByRole("button", { name: "a" }));
    fireEvent.click(cpu.getByRole("button", { name: "Quit a" }));
    fireEvent.click(cpu.getAllByRole("button", { name: "Quit" })[0] as HTMLElement);
    expect(quitCalls()).toEqual([["quit_app", { key: "a", force: false }]]);
    await vi.waitFor(() => expect(within(rowIn("cpu", "a")).getByRole("status")).toHaveTextContent("Quitting…"));
    expect(within(rowIn("memory", "a")).getByRole("status")).toHaveTextContent("");
  });
});
