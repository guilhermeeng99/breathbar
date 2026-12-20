import { fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CulpritDto, ReasonDto } from "@/lib/ipc";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { accept, mockQuit, quittable, readyApps, snapshotWith } from "@/test/quit-data";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, renderPanel } from "@/test/render-panel";
import { row } from "@/test/top-apps-data";

let quitCalls: ReturnType<typeof mockQuit>;

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
  captureListeners();
  mockResizeObserver();
  quitCalls = mockQuit(async () => "sent");
});

function culprit(key: string | null, over: Partial<CulpritDto> = {}): CulpritDto {
  return { key, name: key ?? "", memoryBytes: 1, cpuPct: 0, cause: null, ...over };
}

function reason(over: Partial<ReasonDto>): ReasonDto {
  return {
    kind: "swapping",
    severity: "strained",
    dimension: "memory",
    sinceUnix: 1,
    temporary: false,
    value: null,
    byRealFree: false,
    appKey: null,
    culprits: [],
    ...over,
  };
}

const card = () => document.querySelector(".verdict-card") as HTMLElement;
const apps = readyApps([quittable("a"), row("denied", 1, 0)]);

describe("verdict quit suggestion (SPEC-0014 AC-9)", () => {
  it("memory reason with a quittable culprit: Quit {app}, confirmed inside the card", async () => {
    renderPanel();
    accept(snapshotWith(1, apps, [reason({ culprits: [culprit("a")] })]));
    const button = within(card()).getByRole("button", { name: "Quit a" });
    expect(button).toHaveClass("bb-button--secondary");
    fireEvent.click(button);
    const group = within(card()).getByRole("group", { name: "Quit a?" });
    expect(document.activeElement).toBe(within(group).getByRole("button", { name: "Cancel" }));
    fireEvent.click(within(group).getByRole("button", { name: "Quit" }));
    expect(quitCalls()).toEqual([["quit_app", { key: "a", force: false }]]);
    await vi.waitFor(() => expect(within(card()).getByText("Quitting…")).toBeInTheDocument());
    // The status shows where the flow started, not twice.
    expect(document.querySelector('li[data-key="a"] .quit-status')).toHaveTextContent("");
  });

  it("Esc in the card's confirmation cancels and returns focus to the suggestion", () => {
    renderPanel();
    accept(snapshotWith(1, apps, [reason({ dimension: "cpu", kind: "cpuRunaway", appKey: "a" })]));
    fireEvent.click(within(card()).getByRole("button", { name: "Quit a" }));
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Escape" });
    expect(document.activeElement).toBe(within(card()).getByRole("button", { name: "Quit a" }));
  });

  it.each([
    ["a culprit with a cause", reason({ culprits: [culprit("a", { cause: { id: "icloud", certainty: "measured" } })] })],
    ["the system bucket", reason({ culprits: [culprit(null)] })],
    ["a denied row", reason({ culprits: [culprit("denied")] })],
    ["storage", reason({ kind: "diskLow", dimension: "storage", value: 1, culprits: [culprit("a")] })],
  ])("no Quit for %s", (_, r) => {
    renderPanel();
    accept(snapshotWith(1, apps, [r]));
    expect(within(card()).queryByRole("button", { name: /^Quit / })).toBeNull();
    if (r.kind === "diskLow") {
      expect(screen.getByRole("button", { name: "See what is using the disk" })).toBeInTheDocument();
    }
  });
});
