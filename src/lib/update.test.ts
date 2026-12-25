import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { createTranslator } from "./i18n";
import { flatten } from "./locale-parity";
import {
  applyUpdate,
  checkForUpdates,
  getUpdateStatus,
  isUpdateStatus,
  parseStamped,
  unavailableKey,
  WHYS,
} from "./update";

/** SPEC-0022 AC-10 (types, guard, strings). */

const KEYS = [
  "update.ready",
  "update.restart",
  "update.installing",
  "update.error.install",
  "update.legend",
  "update.auto.label",
  "update.auto.hint",
  "update.checkNow",
  "update.status.checking",
  "update.status.upToDate",
  "update.status.downloading",
  "update.status.failed",
  "update.status.failedManual",
  "update.unavailable.translocated",
  "update.unavailable.dev",
];

beforeEach(() => vi.mocked(invoke).mockReset());

describe("isUpdateStatus", () => {
  it.each([
    { state: "unavailable", why: "noKey" },
    { state: "unavailable", why: "translocated" },
    { state: "idle", last: null },
    { state: "idle", last: "upToDate" },
    { state: "idle", last: "failed" },
    { state: "checking" },
    { state: "downloading", version: "1.0.1" },
    { state: "ready", version: "1.0.1", installError: false },
    { state: "installing", version: "1.0.1" },
  ])("accepts %j", (v) => expect(isUpdateStatus(v)).toBe(true));

  it.each([
    null,
    "ready",
    {},
    { state: "unavailable", why: "other" },
    { state: "idle" },
    { state: "idle", last: "ok" },
    { state: "downloading" },
    { state: "ready", version: "1.0.1" },
    { state: "installing", version: 1 },
    { state: "done" },
  ])("rejects %j", (v) => expect(isUpdateStatus(v)).toBe(false));
});

describe("strings", () => {
  it("both catalogs have every update key", () => {
    for (const catalog of [ptBR, en]) {
      const keys = flatten(catalog);
      for (const key of KEYS) expect(keys.has(key), key).toBe(true);
    }
  });

  it.each(["pt-BR", "en"] as const)("%s: every Why maps to a defined, non-empty string", (locale) => {
    const error = vi.spyOn(console, "error");
    const t = createTranslator(locale);
    for (const why of WHYS) {
      const text = t(unavailableKey(why));
      expect(text.trim().length, why).toBeGreaterThan(0);
      expect(text, why).not.toMatch(/^update\./);
    }
    expect(error).not.toHaveBeenCalled();
    expect(t(unavailableKey("translocated"))).not.toBe(t(unavailableKey("devBuild")));
    error.mockRestore();
  });
});

describe("IPC wrappers", () => {
  it("get_update_status: a valid value passes, anything else is null and logged", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ seq: 4, state: "checking" });
    expect(await getUpdateStatus()).toEqual({ status: { state: "checking" }, seq: 4 });
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockResolvedValueOnce({ seq: 0, state: "nope" });
    expect(await getUpdateStatus()).toBeNull();
    vi.mocked(invoke).mockRejectedValueOnce("ipc");
    expect(await getUpdateStatus()).toBeNull();
    expect(error).toHaveBeenCalledTimes(2);
    error.mockRestore();
  });

  it("parseStamped: needs a non-negative integer seq (code review)", () => {
    expect(parseStamped({ seq: 2, state: "ready", version: "1.0.1", installError: false })).toEqual({
      status: { state: "ready", version: "1.0.1", installError: false },
      seq: 2,
    });
    for (const seq of [undefined, -1, 1.5, "3", null]) {
      expect(parseStamped({ seq, state: "checking" }), String(seq)).toBeNull();
    }
    expect(parseStamped({ seq: 1, state: "nope" })).toBeNull();
  });

  it("get_update_status without a seq is invalid", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockResolvedValueOnce({ state: "checking" });
    expect(await getUpdateStatus()).toBeNull();
    expect(error).toHaveBeenCalledTimes(1);
    error.mockRestore();
  });

  it("check and apply call their commands with no arguments", async () => {
    vi.mocked(invoke).mockResolvedValue(undefined);
    await checkForUpdates();
    await applyUpdate();
    expect(vi.mocked(invoke).mock.calls).toEqual([["check_for_updates"], ["apply_update"]]);
    vi.mocked(invoke).mockRejectedValueOnce("notReady");
    await expect(applyUpdate()).rejects.toBe("notReady");
  });
});
