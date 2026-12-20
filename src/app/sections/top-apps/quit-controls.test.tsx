import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { accept, mockQuit, quittable, readyApps, snapshotWith } from "@/test/quit-data";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, renderPanel } from "@/test/render-panel";
import { row } from "@/test/top-apps-data";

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

const li = (key: string) => document.querySelector(`li[data-key="${key}"]`) as HTMLElement;
const rowButton = (name: string) => screen.getByRole("button", { name });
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
    expect(within(region).getByRole("checkbox", { name: "Don't notify me about this app" })).toBeVisible();
    for (const kind of ["others", "system"]) {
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
          quittable("node", { ownRow: true, processCount: 3, processes: node }),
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
});
