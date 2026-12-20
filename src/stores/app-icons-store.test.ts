import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { resetAppIconsStore, useAppIconsStore } from "./app-icons-store";

const request = (keys: string[]) => useAppIconsStore.getState().requestIcons(keys);
const iconCalls = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "get_app_icons");

beforeEach(() => {
  resetAppIconsStore();
  vi.mocked(invoke).mockReset();
});

describe("app icons store (SPEC-0011 §3.4)", () => {
  it("records only returned keys and skips recorded or in-flight ones", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ a: "data:image/png;base64,QQ==", b: null });
    request(["a", "b", "c", "a"]);
    request(["a", "b"]);
    expect(iconCalls()).toHaveLength(1);
    expect(iconCalls()[0]?.[1]).toEqual({ keys: ["a", "b", "c"] });
    await vi.waitFor(() => expect(useAppIconsStore.getState().inFlight.size).toBe(0));
    expect(useAppIconsStore.getState().icons).toEqual({ a: "data:image/png;base64,QQ==", b: null });
    vi.mocked(invoke).mockResolvedValueOnce({});
    request(["a", "b", "c"]);
    expect(iconCalls()[1]?.[1]).toEqual({ keys: ["c"] });
  });

  it("a failed invoke logs and clears the in-flight marks", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValueOnce(new Error("boom"));
    request(["a"]);
    await vi.waitFor(() => expect(useAppIconsStore.getState().inFlight.size).toBe(0));
    expect(error).toHaveBeenCalled();
    expect(useAppIconsStore.getState().icons).toEqual({});
    vi.mocked(invoke).mockResolvedValueOnce({ a: null });
    request(["a"]);
    expect(iconCalls()).toHaveLength(2);
    error.mockRestore();
  });
});
