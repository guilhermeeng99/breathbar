import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PanelSnapshot } from "@/lib/ipc";
import { createPlayer, QUIT_MS, SCAN_MS } from "./player";

const keys = (s: PanelSnapshot) => (s.apps.status === "ready" ? s.apps.rows.map((r) => r.key) : []);

describe("demo player (SPEC-0028 AC-4)", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("closes two apps asked to quit at almost the same time", () => {
    const shown: number[] = [];
    const player = createPlayer("strained", (s) => shown.push(s.seq));
    player.quit("chrome");
    vi.advanceTimersByTime(100);
    player.quit("slack");
    vi.advanceTimersByTime(QUIT_MS * 2);
    expect(keys(player.snapshot())).toEqual(["figma", "spotify", "mail"]);
    expect(player.snapshot().health.verdict).toBe("ok");
    expect([...shown].sort((a, b) => a - b)).toEqual(shown);
    expect(new Set(shown).size).toBe(shown.length);
  });

  it("forgets a running quit and scan when the scene changes", () => {
    const player = createPlayer("strained", () => {});
    player.quit("chrome");
    player.rescan();
    vi.advanceTimersByTime(100);
    player.play("strained");
    const before = player.snapshot();
    vi.advanceTimersByTime(QUIT_MS + SCAN_MS);
    expect(player.snapshot()).toBe(before);
    expect(keys(before)).toContain("chrome");
    expect(before.storage?.scan.running).toBe(false);
  });

  it("checks the storage again and updates the time", () => {
    const player = createPlayer("ok", () => {});
    const old = player.snapshot().storage?.scan.result?.finishedAtUnix ?? 0;
    expect(player.rescan().outcome).toBe("started");
    vi.advanceTimersByTime(10);
    expect(player.snapshot().storage?.scan.running).toBe(true);
    expect(player.rescan().outcome).toBe("alreadyRunning");
    vi.advanceTimersByTime(SCAN_MS);
    expect(player.snapshot().storage?.scan.running).toBe(false);
    expect(player.snapshot().storage?.scan.result?.finishedAtUnix).toBeGreaterThan(old);
  });
});
