import { invoke } from "@tauri-apps/api/core";
import { describe, expect, it, vi } from "vitest";
import { fixtures } from "@/test/render-panel";
import { getSnapshot, isPanelSnapshot } from "./ipc";

describe("isPanelSnapshot", () => {
  it.each(Object.entries(fixtures))("accepts %s", (_, value) => {
    expect(isPanelSnapshot(value)).toBe(true);
  });

  it.each([
    ["null", null],
    ["no seq", { ...fixtures["snapshot-ok"], seq: "1" }],
    ["unknown level", { ...fixtures["snapshot-ok"], health: { verdict: "meh", sinceUnix: 1, reasons: [] } }],
    ["no reasons", { ...fixtures["snapshot-ok"], health: { verdict: "ok", sinceUnix: 1 } }],
    ["unknown apps status", { ...fixtures["snapshot-ok"], apps: { status: "later" } }],
    ["ready without rows", { ...fixtures["snapshot-ok"], apps: { status: "ready" } }],
  ])("rejects %s", (_, value) => {
    expect(isPanelSnapshot(value)).toBe(false);
  });
});

describe("getSnapshot", () => {
  it("returns null before the first report, the snapshot after", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    await expect(getSnapshot()).resolves.toBeNull();
    vi.mocked(invoke).mockResolvedValueOnce(fixtures["snapshot-ok"]);
    await expect(getSnapshot()).resolves.toEqual(fixtures["snapshot-ok"]);
    expect(invoke).toHaveBeenCalledWith("get_snapshot");
  });

  it("rejects an invalid payload", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ seq: 1 });
    await expect(getSnapshot()).rejects.toThrow("invalid snapshot");
  });
});
