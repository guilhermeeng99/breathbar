import { invoke } from "@tauri-apps/api/core";
import { renderHook } from "@testing-library/react";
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
  vi.mocked(invoke).mockImplementation(async (cmd) => (cmd === "get_update_status" ? reply : undefined));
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
    events.emit("update:changed", { state: "ready", version: "1.0.1", installError: false });
    expect(status()).toEqual({ state: "ready", version: "1.0.1", installError: false });
    events.emit("update:changed", { state: "ready" });
    expect(status()).toEqual({ state: "ready", version: "1.0.1", installError: false });
    expect(error).toHaveBeenCalledTimes(1);
  });

  it("re-reads on panel:will-show (a hidden panel may miss events)", async () => {
    renderHook(() => useUpdateFeed());
    await vi.waitFor(() => expect(events.count("panel:will-show")).toBe(1));
    await vi.waitFor(() => expect(status()).not.toBeNull());
    reply = { state: "ready", version: "2.0.0", installError: false };
    events.emit("panel:will-show", { arrowX: null });
    expect(statusCalls()).toHaveLength(2);
    await vi.waitFor(() => expect(status()).toEqual(reply));
  });

  it("a failed read keeps the last status", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    useUpdateStore.getState().receive({ state: "checking" });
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
