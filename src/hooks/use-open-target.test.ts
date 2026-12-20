import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useOpenTarget } from "./use-open-target";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("useOpenTarget (SPEC-0010 AC-19)", () => {
  it("sends one command for two triggers within 1 s, another after", async () => {
    const open = vi.fn(() => Promise.resolve());
    const { result } = renderHook(() => useOpenTarget(open));
    await act(async () => {
      result.current.trigger();
      vi.advanceTimersByTime(999);
      result.current.trigger();
    });
    expect(open).toHaveBeenCalledTimes(1);
    await act(async () => {
      vi.advanceTimersByTime(1);
      result.current.trigger();
    });
    expect(open).toHaveBeenCalledTimes(2);
  });

  it("a rejection sets failed and logs once; a later success clears it", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const open = vi.fn<() => Promise<void>>().mockRejectedValueOnce(new Error("no")).mockResolvedValue();
    const { result } = renderHook(() => useOpenTarget(open));
    await act(async () => result.current.trigger());
    expect(result.current.failed).toBe(true);
    expect(error).toHaveBeenCalledTimes(1);
    await act(async () => {
      vi.advanceTimersByTime(1_000);
      result.current.trigger();
    });
    expect(open).toHaveBeenCalledTimes(2);
    expect(result.current.failed).toBe(false);
  });

  it("a synchronous throw counts as a rejection", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const { result } = renderHook(() =>
      useOpenTarget(() => {
        throw new Error("sync");
      }),
    );
    await act(async () => result.current.trigger());
    expect(result.current.failed).toBe(true);
  });
});
