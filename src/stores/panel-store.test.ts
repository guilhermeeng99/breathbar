import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PanelSnapshot } from "@/lib/ipc";
import { fixtures } from "@/test/render-panel";
import { resetPanelStore, usePanelStore } from "./panel-store";

const snap = (seq: number): PanelSnapshot => ({ ...fixtures["snapshot-ok"], seq });
const store = () => usePanelStore.getState();

beforeEach(() => resetPanelStore());
afterEach(() => vi.restoreAllMocks());

describe("panel store (AC-5)", () => {
  it("accept(null) keeps loading", () => {
    store().accept(null);
    expect(store().status).toBe("loading");
    expect(store().snapshot).toBeNull();
  });

  it("keeps only a higher seq", () => {
    store().accept(snap(5));
    expect(store().status).toBe("ready");
    const five = store().snapshot;
    store().accept(snap(4));
    store().accept(snap(5));
    expect(store().snapshot).toBe(five);
    store().accept(snap(6));
    expect(store().snapshot?.seq).toBe(6);
  });

  it("fail() is an error only without a snapshot", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    store().fail(new Error("x"));
    expect(store().status).toBe("error");
    store().accept(snap(1));
    expect(store().status).toBe("ready");
    store().fail(new Error("y"));
    expect(store().status).toBe("ready");
    expect(store().snapshot?.seq).toBe(1);
  });

  it("resetView bumps viewEpoch", () => {
    store().resetView();
    store().resetView();
    expect(store().viewEpoch).toBe(2);
  });
});
