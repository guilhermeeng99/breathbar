import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { UpdateStatus } from "@/lib/update";
import { captureListeners } from "@/test/render-panel";
import { resetUpdateStore, useUpdateFeed, useUpdateStore } from "./update-store";

/** SPEC-0022 AC-10: the store's bootstrap, event and panel:will-show re-read. */

let events: ReturnType<typeof captureListeners>;
let reply: unknown;
const statusCalls = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "get_update_status");
const status = () => useUpdateStore.getState().status;

beforeEach(() => {
  resetUpdateStore();
  events = captureListeners();
  reply = { state: "idle", last: null } satisfies UpdateStatus;
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (cmd) =>
    cmd === "get_update_status" ? (typeof reply === "object" ? { seq: 0, ...reply } : reply) : undefined,
  );
});

afterEach(() => vi.restoreAllMocks());

describe("useUpdateFeed", () => {
  it("bootstraps with get_update_status", async () => {
    expect(status()).toBeNull();
    renderHook(() => useUpdateFeed());
    await vi.waitFor(() => expect(status()).toEqual({ state: "idle", last: null }));
    expect(statusCalls()).toHaveLength(1);
  });

  it("update:changed reaches the store; an invalid payload is dropped", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    renderHook(() => useUpdateFeed());
    await vi.waitFor(() => expect(events.count("update:changed")).toBe(1));
    await vi.waitFor(() => expect(status()).not.toBeNull());
    events.emit("update:changed", { seq: 1, state: "ready", version: "1.0.1", installError: false });
    expect(status()).toEqual({ state: "ready", version: "1.0.1", installError: false });
    events.emit("update:changed", { seq: 2, state: "ready" });
    events.emit("update:changed", { state: "checking" });
    expect(status()).toEqual({ state: "ready", version: "1.0.1", installError: false });
    expect(error).toHaveBeenCalledTimes(2);
  });

  it("re-reads on panel:will-show (a hidden panel may miss events)", async () => {
    renderHook(() => useUpdateFeed());
    await vi.waitFor(() => expect(events.count("panel:will-show")).toBe(1));
    await vi.waitFor(() => expect(status()).not.toBeNull());
    reply = { seq: 1, state: "ready", version: "2.0.0", installError: false };
    events.emit("panel:will-show", { arrowX: null });
    expect(statusCalls()).toHaveLength(2);
    await vi.waitFor(() => expect(status()).toEqual({ state: "ready", version: "2.0.0", installError: false }));
  });

  // Code review: a reply that loses the race with a newer event is dropped.
  it("a stale get_update_status reply does not overwrite a newer update:changed", async () => {
    renderHook(() => useUpdateFeed());
    await vi.waitFor(() => expect(status()).not.toBeNull());
    let answer: (v: unknown) => void = () => {};
    vi.mocked(invoke).mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
    events.emit("panel:will-show", { arrowX: null }); // reads Downloading (seq 2)…
    events.emit("update:changed", { seq: 3, state: "ready", version: "1.0.1", installError: false });
    answer({ seq: 2, state: "downloading", version: "1.0.1" }); // …answered late
    await act(async () => {});
    expect(status()).toEqual({ state: "ready", version: "1.0.1", installError: false });
    expect(useUpdateStore.getState().seq).toBe(3);
    // A reply with the same seq changes nothing either; a newer one is taken.
    reply = { seq: 3, state: "checking" };
    events.emit("panel:will-show", { arrowX: null });
    await act(async () => {});
    expect(status()).toEqual({ state: "ready", version: "1.0.1", installError: false });
    reply = { seq: 4, state: "installing", version: "1.0.1" };
    events.emit("panel:will-show", { arrowX: null });
    await vi.waitFor(() => expect(status()).toEqual({ state: "installing", version: "1.0.1" }));
  });

  // Code review: the bootstrap read starts only once both listeners are in,
  // so an event published while subscribing is not lost behind the read.
  it("bootstraps only after both listeners are registered", async () => {
    const pending: Array<() => void> = [];
    const real = vi.mocked(listen).getMockImplementation();
    vi.mocked(listen).mockImplementation(
      (name, handler) =>
        new Promise((resolve) => {
          pending.push(() => resolve(real!(name, handler)));
        }),
    );
    renderHook(() => useUpdateFeed());
    await act(async () => {});
    expect(statusCalls()).toHaveLength(0);
    expect(pending).toHaveLength(2);
    pending[0]!();
    await act(async () => {});
    expect(statusCalls()).toHaveLength(0);
    pending[1]!();
    await vi.waitFor(() => expect(statusCalls()).toHaveLength(1));
    await vi.waitFor(() => expect(status()).toEqual({ state: "idle", last: null }));
  });

  it("a failed read keeps the last status", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    useUpdateStore.getState().receive({ state: "checking" }, 5);
    reply = "garbage";
    renderHook(() => useUpdateFeed());
    await vi.waitFor(() => expect(error).toHaveBeenCalled());
    expect(status()).toEqual({ state: "checking" });
  });

  it("unlistens on unmount", async () => {
    const { unmount } = renderHook(() => useUpdateFeed());
    await vi.waitFor(() => expect(events.count("update:changed")).toBe(1));
    unmount();
    expect(events.count("update:changed")).toBe(0);
    expect(events.count("panel:will-show")).toBe(0);
  });
});
