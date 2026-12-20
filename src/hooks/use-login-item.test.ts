import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { act, fireEvent, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useLoginItem } from "./use-login-item";

type Handler = (event: { payload: unknown }) => void;

let handlers: Record<string, Handler> = {};
let status = "off";

beforeEach(() => {
  handlers = {};
  status = "off";
  vi.mocked(listen).mockImplementation((name, handler) => {
    handlers[name] = handler as Handler;
    return Promise.resolve(() => {});
  });
  vi.mocked(invoke).mockImplementation((cmd) => (cmd === "get_login_item" ? Promise.resolve(status) : Promise.resolve()));
});

afterEach(() => {
  vi.mocked(listen).mockImplementation(() => Promise.resolve(() => {}));
  vi.mocked(invoke).mockImplementation(() => Promise.resolve());
  vi.restoreAllMocks();
});

const reads = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "get_login_item").length;

describe("useLoginItem (SPEC-0016 AC-6)", () => {
  it("reads on mount, on window focus and on login-item:changed", async () => {
    const { result } = renderHook(() => useLoginItem());
    await act(async () => {});
    expect(reads()).toBe(1);
    expect(result.current.state).toBe("off");

    status = "needsApproval";
    await act(async () => {
      fireEvent.focus(window);
    });
    expect(reads()).toBe(2);
    expect(result.current.state).toBe("needsApproval");

    act(() => handlers["login-item:changed"]?.({ payload: "on" }));
    expect(result.current.state).toBe("on");
  });

  it("drops an invalid event and reads an invalid reply as unavailable", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    status = "weird";
    const { result } = renderHook(() => useLoginItem());
    await act(async () => {});
    expect(result.current.state).toBe("unavailable");
    act(() => handlers["login-item:changed"]?.({ payload: 7 }));
    expect(result.current.state).toBe("unavailable");
    expect(error).toHaveBeenCalledTimes(2);
  });

  it("toggle while busy is ignored", async () => {
    let resolveSet: (v: string) => void = () => {};
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "set_login_item") return new Promise((r) => (resolveSet = r as (v: string) => void));
      return Promise.resolve(status);
    });
    const { result } = renderHook(() => useLoginItem());
    await act(async () => {});
    act(() => result.current.toggle());
    expect(result.current.busy).toBe(true);
    act(() => result.current.toggle());
    const sets = vi.mocked(invoke).mock.calls.filter(([c]) => c === "set_login_item");
    expect(sets).toEqual([["set_login_item", { enabled: true }]]);
    await act(async () => resolveSet("on"));
    expect(result.current).toMatchObject({ state: "on", busy: false, error: false });
  });

  it("a rejection sets the error until the next success", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "set_login_item") return Promise.reject("failed");
      return Promise.resolve(status);
    });
    const { result } = renderHook(() => useLoginItem());
    await act(async () => {});
    await act(async () => result.current.toggle());
    expect(result.current.error).toBe(true);
    vi.mocked(invoke).mockImplementation((cmd) => Promise.resolve(cmd === "set_login_item" ? "on" : status));
    await act(async () => result.current.toggle());
    expect(result.current.error).toBe(false);
  });
});
