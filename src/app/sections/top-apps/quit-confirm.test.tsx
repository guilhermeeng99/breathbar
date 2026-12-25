import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { accept, card, mockQuit, quittable, readyApps, rowIn, snapshotWith } from "@/test/quit-data";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, renderPanel } from "@/test/render-panel";

let quitCalls: ReturnType<typeof mockQuit>;

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
  captureListeners();
  mockResizeObserver();
  quitCalls = mockQuit(async () => "sent");
});

const li = (key: string) => rowIn("memory", key);
const rowButton = (name: string) => within(card("memory")).getByRole("button", { name });

/** Expands row `key` and opens its confirmation from the action bar. */
function openConfirm(key: string) {
  fireEvent.click(rowButton(key));
  fireEvent.click(rowButton(`Quit ${key}`));
}

describe("the quit confirmation follows the snapshot and the user (SPEC-0014 AC-24)", () => {
  // The click must go to a list the user has read.
  it("the second and third click of a multiple click neither send nor open", () => {
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("a")])));
    openConfirm("a");
    const ok = () => within(li("a")).getAllByRole("button", { name: "Quit" })[0] as HTMLElement;
    fireEvent.click(ok(), { detail: 2 });
    fireEvent.click(ok(), { detail: 3 });
    expect(quitCalls()).toHaveLength(0);
    fireEvent.click(rowButton("Cancel"));
    fireEvent.click(rowButton("Quit a"), { detail: 2 });
    expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
    fireEvent.click(rowButton("Quit a"), { detail: 1 });
    fireEvent.click(ok(), { detail: 1 });
    expect(quitCalls()).toHaveLength(1);
  });

  // Rust publishes the list before the command answers.
  it("the focus goes back to the trigger when a snapshot arrives before noApp", async () => {
    let answer = () => {};
    quitCalls = mockQuit(() => new Promise((_, reject) => (answer = () => reject("noApp"))));
    renderPanel();
    accept(snapshotWith(1, readyApps([quittable("python")])));
    openConfirm("python");
    const buttons = ["Cancel", "Quit"].map(
      (name) => within(li("python")).getAllByRole("button", { name })[0] as HTMLButtonElement,
    );
    const ok = buttons[1] as HTMLButtonElement;
    ok.focus();
    fireEvent.click(ok);
    // WebKit takes the focus from a button that becomes `disabled`; jsdom does not.
    if (ok.disabled) ok.blur();
    for (const b of buttons) {
      expect(b).toHaveAttribute("aria-disabled", "true");
      fireEvent.click(b);
    }
    expect(quitCalls()).toHaveLength(1);
    accept(snapshotWith(2, readyApps([quittable("python", { quitAsksApp: false })])));
    expect(document.activeElement).toBe(ok);
    await act(async () => answer());
    expect(within(li("python")).getByRole("status")).toHaveTextContent(/has no open app to answer/);
    expect(document.activeElement).toBe(rowButton("Quit python"));
  });

  // a frozen row keeps its last list, which nothing updates.
  it("the quit confirmation closes when its row leaves the snapshot; the force one stays", () => {
    renderPanel();
    const all = [quittable("a"), quittable("s", { quit: "stillRunning" }), quittable("b")];
    accept(snapshotWith(1, readyApps(all)));
    fireEvent.click(rowButton("s"));
    fireEvent.click(within(li("s")).getByRole("button", { name: "Force quit…" }));
    openConfirm("a");
    expect(document.activeElement).toBe(within(li("a")).getByRole("button", { name: "Cancel" }));
    accept(snapshotWith(2, readyApps([quittable("b")])));
    expect(li("a")).not.toBeNull();
    expect(within(li("a")).queryByRole("group", { name: "Quit a?" })).toBeNull();
    expect(document.activeElement).toBe(rowButton("a"));
    expect(within(li("s")).getByRole("group", { name: "Force s to quit?" })).toBeInTheDocument();
    // It does not come back by itself with the row.
    accept(snapshotWith(3, readyApps(all)));
    expect(within(li("a")).queryByRole("group", { name: "Quit a?" })).toBeNull();
    expect(rowButton("Quit a")).toBeVisible();
    expect(quitCalls()).toHaveLength(0);
  });
});
