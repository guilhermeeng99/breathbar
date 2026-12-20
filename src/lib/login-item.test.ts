import { invoke } from "@tauri-apps/api/core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { getLoginItem, isLoginState, openLoginItemsSettings, setLoginItem } from "./login-item";

afterEach(() => vi.restoreAllMocks());

describe("login-item (SPEC-0016 AC-6)", () => {
  it("accepts exactly the four states", () => {
    for (const s of ["on", "off", "needsApproval", "unavailable"]) expect(isLoginState(s)).toBe(true);
    for (const s of ["On", "approval", "", null, 1, undefined]) expect(isLoginState(s)).toBe(false);
  });

  it("passes valid replies through", async () => {
    vi.mocked(invoke).mockResolvedValueOnce("needsApproval");
    await expect(getLoginItem()).resolves.toBe("needsApproval");
    expect(invoke).toHaveBeenLastCalledWith("get_login_item");
    vi.mocked(invoke).mockResolvedValueOnce("on");
    await expect(setLoginItem(true)).resolves.toBe("on");
    expect(invoke).toHaveBeenLastCalledWith("set_login_item", { enabled: true });
  });

  it("an invalid reply logs and reads as unavailable", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockResolvedValueOnce("enabled");
    await expect(getLoginItem()).resolves.toBe("unavailable");
    vi.mocked(invoke).mockResolvedValueOnce({ state: "on" });
    await expect(setLoginItem(false)).resolves.toBe("unavailable");
    expect(error).toHaveBeenCalledTimes(2);
  });

  it("a rejection carries the error code", async () => {
    vi.mocked(invoke).mockRejectedValueOnce("signature");
    await expect(setLoginItem(true)).rejects.toBe("signature");
  });

  it("opens Login Items", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);
    await openLoginItemsSettings();
    expect(invoke).toHaveBeenLastCalledWith("open_login_items_settings");
  });
});
