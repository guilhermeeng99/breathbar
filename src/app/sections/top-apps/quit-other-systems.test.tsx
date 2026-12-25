import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AppRowDto } from "@/lib/ipc";
import type { Os } from "@/lib/os";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { mockAnimationFrame } from "@/test/animation-frame";
import { accept, card, mockQuit, quittable, readyApps, rowIn, snapshotWith } from "@/test/quit-data";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, renderPanel } from "@/test/render-panel";

const system = vi.hoisted(() => ({ os: "macos" as Os }));
vi.mock("@/lib/os", async (original) => ({
  ...(await original<typeof import("@/lib/os")>()),
  get OS() {
    return system.os;
  },
}));

let quitCalls: ReturnType<typeof mockQuit>;
let frames: ReturnType<typeof mockAnimationFrame>;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  frames = mockAnimationFrame();
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
  captureListeners();
  mockResizeObserver();
  quitCalls = mockQuit(async () => "sent");
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  system.os = "macos";
});

const li = () => rowIn("memory", "a");
const button = (name: string) => within(li()).getByRole("button", { name });
const group = () => within(card("memory")).queryByRole("group", { name: /a\?$/ });

/** What the browser does after a change: a frame, the paint, then timers. */
const paint = () =>
  act(() => {
    frames.flush();
    vi.runAllTimers();
  });

const NO_WINDOW: Partial<AppRowDto> = {
  quitAsksApp: false,
  processCount: 1,
  processes: [{ pid: 700, name: "a", memoryBytes: 1, cpuPct: 0 }],
};

function show(seq: number, extra: Partial<AppRowDto>) {
  accept(snapshotWith(seq, readyApps([quittable("a", extra)])));
}

function open(os: Os, extra: Partial<AppRowDto>) {
  system.os = os;
  renderPanel();
  show(1, extra);
  fireEvent.click(within(card("memory")).getByRole("button", { name: "a" }));
  fireEvent.click(button(os === "windows" ? "Close a" : "Quit a"));
}

describe("the note of a row that cannot be asked (SPEC-0032 AC-11)", () => {
  it("Windows: says that it happens at once, and looks like the force question", () => {
    open("windows", { ...NO_WINDOW, quitNote: "endsNow" });
    expect(group()).toHaveAccessibleName("End a?");
    expect(group()).toHaveAccessibleDescription(/a \(process 700\).*This happens at once, and anything unsaved is lost\.$/);
    expect(button("End task")).toHaveClass("bb-button--danger");
    fireEvent.click(button("End task"));
    // Only the look: it is still the first question.
    expect(quitCalls()[0]?.[1]).toMatchObject({ key: "a", force: false });
  });

  it("Linux: warns, and stays the normal question", () => {
    open("linux", { ...NO_WINDOW, quitNote: "mayLose" });
    expect(group()).toHaveAccessibleName("Quit a?");
    expect(group()).toHaveAccessibleDescription(/a \(process 700\).*Anything unsaved may be lost\. Save it first\.$/);
    expect(button("Quit")).not.toHaveClass("bb-button--danger");
  });

  it("without the field the markup is the one of macOS", () => {
    open("macos", NO_WINDOW);
    expect(group()?.querySelector(".quit-body")?.innerHTML).toBe(
      '<p class="m-0">Breathbar will ask this process to end:</p>' +
        '<ul class="quit-processes"><li data-user-data="true">a (process 700)</li></ul>',
    );
    expect(group()).toHaveAccessibleName("Quit a?");
    expect(button("Quit")).not.toHaveClass("bb-button--danger");
  });

  it.each([
    ["appears", {}, { ...NO_WINDOW, quitNote: "endsNow" }],
    ["goes away", { ...NO_WINDOW, quitNote: "endsNow" }, {}],
    ["changes", { ...NO_WINDOW, quitNote: "mayLose" }, { ...NO_WINDOW, quitNote: "endsNow" }],
  ] satisfies [string, Partial<AppRowDto>, Partial<AppRowDto>][])(
    "a note that %s closes the open confirmation",
    (_, before, after) => {
      open("windows", before);
      expect(group()).not.toBeNull();
      show(2, before);
      expect(group()).not.toBeNull();
      show(3, after);
      expect(group()).toBeNull();
      expect(document.activeElement).toBe(button("Close a"));
      expect(quitCalls()).toHaveLength(0);
      // It opens again, with the new words, and stays.
      fireEvent.click(button("Close a"));
      show(4, after);
      expect(group()).not.toBeNull();
    },
  );

  it("a new note does not close the force question, which it does not change", () => {
    system.os = "windows";
    renderPanel();
    show(1, { quit: "stillRunning" });
    fireEvent.click(within(card("memory")).getByRole("button", { name: "a" }));
    fireEvent.click(button("End task…"));
    show(2, { ...NO_WINDOW, quit: "stillRunning", quitNote: "endsNow" });
    expect(group()).toHaveAccessibleDescription(/^(?!.*happens at once)/);
  });
});

// Near the clock an app can be in the row of the app that started it.
describe("a row that left the panel after a request (SPEC-0032 §3.9)", () => {
  const status = () => within(li()).getByRole("status");
  /** The person closes it; its last phase in the panel is `last`, and then the row goes. */
  const leave = async (os: Os, last: AppRowDto["quit"], running?: string[]) => {
    open(os, {});
    fireEvent.click(button(os === "windows" ? "Close" : "Quit"));
    await act(async () => {});
    show(2, { quit: last });
    accept(snapshotWith(3, readyApps([quittable("b")], running)));
  };

  it.each(["quitting", "stillRunning", "failed"] as const)("still runs, then has closed (last phase %s)", async (last) => {
    await leave("linux", last, ["a"]);
    expect(status()).toHaveTextContent("Some processes of a are still running.");
    expect(within(li()).queryByRole("button", { name: "Force quit…" })).toBeNull();
    accept(snapshotWith(4, readyApps([quittable("b")])));
    expect(status()).toHaveTextContent("a has closed.");
    expect(within(li()).queryByRole("button", { name: "Force quit…" })).toBeNull();
  });

  it("Windows says that it may be near the clock", async () => {
    await leave("windows", "quitting", ["a"]);
    expect(status()).toHaveTextContent("a is still running. Some apps stay near the clock after their window closes.");
  });

  it("macOS says what the last phase says, as ever", async () => {
    await leave("macos", "stillRunning");
    expect(status()).toHaveTextContent("a is still open. If it's asking to save, answer in its window.");
    expect(within(li()).getByRole("button", { name: "Force quit…" })).toBeInTheDocument();
  });
});

describe("the request names the snapshot on screen (SPEC-0032 §3.9)", () => {
  it.each(["windows", "linux"] as const)("%s: the one that was painted, not the newest", (os) => {
    open(os, NO_WINDOW);
    paint();
    show(2, NO_WINDOW);
    paint();
    // This one is in the page, but the person has not seen it yet.
    show(3, NO_WINDOW);
    fireEvent.click(button(os === "windows" ? "Close" : "Quit"));
    expect(quitCalls()).toEqual([["quit_app", { key: "a", force: false, seq: 2 }]]);
  });

  it("a frame alone is not enough: it runs before the paint", () => {
    open("windows", NO_WINDOW);
    paint();
    show(2, NO_WINDOW);
    act(() => frames.flush());
    fireEvent.click(button("Close"));
    expect(quitCalls()[0]?.[1]).toMatchObject({ seq: 1 });
  });

  it("a confirmation that opens again starts anew", () => {
    open("linux", NO_WINDOW);
    paint();
    fireEvent.click(button("Cancel"));
    show(2, NO_WINDOW);
    fireEvent.click(button("Quit a"));
    paint();
    fireEvent.click(button("Quit"));
    expect(quitCalls()[0]?.[1]).toMatchObject({ seq: 2 });
  });

  it("nothing was painted yet: no seq, and Rust touches nothing", () => {
    open("windows", NO_WINDOW);
    fireEvent.click(button("Close"));
    expect(quitCalls()).toEqual([["quit_app", { key: "a", force: false }]]);
  });

  it("macOS never sends one", () => {
    open("macos", NO_WINDOW);
    paint();
    show(2, NO_WINDOW);
    paint();
    fireEvent.click(button("Quit"));
    expect(quitCalls()).toEqual([["quit_app", { key: "a", force: false }]]);
    expect(screen.getAllByRole("status").length).toBeGreaterThan(0);
  });
});
