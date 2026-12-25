import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { entryOf, resetQuitStore, useQuitStore } from "./quit-store";

const entry = (key: string) => entryOf(useQuitStore.getState().entries, key);

beforeEach(() => {
  resetQuitStore();
  resetPanelStore();
  vi.mocked(invoke).mockReset();
});

describe("quit-store (SPEC-0014 §3.7)", () => {
  it("send calls quit_app once with the key and force, then resolves", async () => {
    vi.mocked(invoke).mockResolvedValue("sent");
    const { dispatch, send } = useQuitStore.getState();
    dispatch("k", { type: "open" }, "cpu");
    expect(entry("k")).toMatchObject({ step: "confirm", origin: "cpu" });
    send("k", null);
    send("k", null);
    expect(entry("k").step).toBe("sending");
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("quit_app", { key: "k", force: false });
    await vi.waitFor(() => expect(entry("k")).toMatchObject({ step: "idle", sent: true }));
  });

  it("send passes the seq on, and leaves it out when there is none (SPEC-0032 §3.9)", () => {
    const { dispatch, send } = useQuitStore.getState();
    for (const [key, seq] of [["a", 7], ["b", undefined]] as const) {
      dispatch(key, { type: "open" }, "memory");
      send(key, null, seq);
    }
    const args = vi.mocked(invoke).mock.calls.map(([, a]) => a);
    expect(args).toStrictEqual([
      { key: "a", force: false, seq: 7 },
      { key: "b", force: false },
    ]);
  });

  it("the origin is the card that changed the step; events without one keep it", () => {
    const { dispatch } = useQuitStore.getState();
    expect(entry("k").origin).toBe("memory");
    dispatch("k", { type: "open" }, "cpu");
    expect(entry("k")).toMatchObject({ step: "confirm", origin: "cpu" });
    // A second open from the other card is no step change: the origin stays.
    dispatch("k", { type: "open" }, "memory");
    expect(entry("k")).toMatchObject({ step: "confirm", origin: "cpu" });
    dispatch("k", { type: "cancel" });
    expect(entry("k")).toMatchObject({ step: "idle", origin: "cpu" });
    dispatch("k", { type: "open" }, "memory");
    expect(entry("k")).toMatchObject({ step: "confirm", origin: "memory" });
  });

  it("send without an open confirmation does nothing", () => {
    useQuitStore.getState().send("k", null);
    expect(invoke).not.toHaveBeenCalled();
  });

  it("a rejection becomes a notice; tooEarly is logged", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValue("tooEarly");
    const { dispatch, send } = useQuitStore.getState();
    dispatch("k", { type: "open" });
    send("k", null);
    await vi.waitFor(() => expect(entry("k").notice).toBe("failed"));
    expect(error).toHaveBeenCalled();
    error.mockRestore();
  });

  it("the home-view reset clears entries and drops late answers", async () => {
    let resolve: (v: unknown) => void = () => {};
    vi.mocked(invoke).mockReturnValue(new Promise((r) => (resolve = r)));
    const { dispatch, send } = useQuitStore.getState();
    dispatch("k", { type: "open" });
    send("k", null);
    usePanelStore.getState().resetView();
    expect(useQuitStore.getState().entries).toEqual({});
    resolve("sent");
    await Promise.resolve();
    await Promise.resolve();
    expect(useQuitStore.getState().entries).toEqual({});
  });
});
