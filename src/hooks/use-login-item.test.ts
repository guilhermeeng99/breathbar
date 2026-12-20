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

  // Code review fix: `get_login_item` is not serialised with `set_login_item`,
  // so a read that started before a change may answer after it.
  it("a read that answers after a change or an event is dropped", async () => {
    const pending: ((v: string) => void)[] = [];
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "get_login_item") return reads() === 1 ? Promise.resolve("off") : new Promise((r) => pending.push(r as (v: string) => void));
      if (cmd === "set_login_item") return Promise.resolve("on");
      return Promise.resolve();
    });
    const { result } = renderHook(() => useLoginItem());
    await act(async () => {});
    expect(result.current).toMatchObject({ state: "off", busy: false });
    // A focus read starts, then the user switches it on.
    act(() => {
      fireEvent.focus(window);
    });
    await act(async () => result.current.toggle());
    expect(result.current.state).toBe("on");
    await act(async () => pending[0]?.("off"));
    expect(result.current.state).toBe("on");
    // Same for a read overtaken by the other window's event.
    act(() => {
      fireEvent.focus(window);
    });
    act(() => handlers["login-item:changed"]?.({ payload: "needsApproval" }));
    await act(async () => pending[1]?.("on"));
    expect(result.current.state).toBe("needsApproval");
    // A read with nothing in between still applies.
    act(() => {
      fireEvent.focus(window);
    });
    await act(async () => pending[2]?.("off"));
    expect(result.current.state).toBe("off");
  });

  it("toggle before the first read does nothing", async () => {
    vi.mocked(invoke).mockImplementation((cmd) => (cmd === "get_login_item" ? new Promise(() => {}) : Promise.resolve("on")));
    const { result } = renderHook(() => useLoginItem());
    expect(result.current.busy).toBe(true);
    act(() => result.current.toggle());
    expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "set_login_item")).toEqual([]);
  });
});

