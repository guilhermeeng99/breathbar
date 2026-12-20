import { invoke } from "@tauri-apps/api/core";
import { renderHook } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SettingsView } from "@/lib/settings";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { resetSettingsStore, useSettingsStore } from "@/stores/settings-store";
import { captureListeners, fixtures } from "@/test/render-panel";
import { usePanelFeed } from "./use-panel-feed";

let events: ReturnType<typeof captureListeners>;
const snapshotCalls = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "get_snapshot");

beforeEach(() => {
  resetPanelStore();
  events = captureListeners();
  vi.mocked(invoke).mockResolvedValue(null);
});

afterEach(() => vi.restoreAllMocks());

const ready = () => vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));

const settingsView = (revision: number, locale: SettingsView["locale"]): SettingsView => ({
  settings: { language: locale, textSize: "normal", displayMode: "a", trayMetric: "memory", notificationsEnabled: true, mutedApps: [], onboarded: false, scanDownloads: false, scanNodeModules: false, autoCheckUpdates: true },
  locale,
  revision,
});

describe("settings re-read on panel:will-show (SPEC-0013 AC-8)", () => {
  afterEach(() => resetSettingsStore());

  it("applies a higher revision and ignores a lower or degraded one", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    useSettingsStore.getState().receive(settingsView(2, "pt-BR"));
    let reply: unknown = settingsView(3, "en");
    vi.mocked(invoke).mockImplementation(async (cmd) => (cmd === "get_settings" ? reply : null));
    renderHook(() => usePanelFeed());
    await ready();
    expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "get_settings")).toHaveLength(0);
    events.emit("panel:will-show", { arrowX: null });
    await vi.waitFor(() => expect(useSettingsStore.getState().view.locale).toBe("en"));

    reply = settingsView(1, "pt-BR");
    events.emit("panel:will-show", { arrowX: null });
    reply = null; // degraded
    events.emit("panel:will-show", { arrowX: null });
    await vi.waitFor(() =>
      expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "get_settings")).toHaveLength(3),
    );
    await Promise.resolve();
    expect(useSettingsStore.getState().view).toEqual(settingsView(3, "en"));
  });
});

describe("usePanelFeed (AC-6)", () => {
  it("fetches on mount and on panel:will-show", async () => {
    renderHook(() => usePanelFeed());
    await ready();
    expect(snapshotCalls()).toHaveLength(1);
    vi.mocked(invoke).mockResolvedValue(fixtures["snapshot-ok"]);
    events.emit("panel:will-show", { arrowX: 10 });
    expect(snapshotCalls()).toHaveLength(2);
    await vi.waitFor(() => expect(usePanelStore.getState().status).toBe("ready"));
  });

  it("a rejected fetch with no snapshot is an error", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValue(new Error("ipc"));
    renderHook(() => usePanelFeed());
    await vi.waitFor(() => expect(usePanelStore.getState().status).toBe("error"));
  });

  it("a valid health:update reaches the store; an invalid one is dropped", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    renderHook(() => usePanelFeed());
    await ready();
    events.emit("health:update", fixtures["snapshot-strained"]);
    expect(usePanelStore.getState().snapshot?.seq).toBe(fixtures["snapshot-strained"].seq);
    events.emit("health:update", { seq: 9999, health: { verdict: "bad" } });
    expect(usePanelStore.getState().snapshot?.seq).toBe(fixtures["snapshot-strained"].seq);
    expect(error).toHaveBeenCalledWith(
      "panel feed: invalid health:update dropped",
      expect.anything(),
    );
  });

  it("panel:hidden bumps viewEpoch", async () => {
    renderHook(() => usePanelFeed());
    await ready();
    events.emit("panel:hidden", null);
    expect(usePanelStore.getState().viewEpoch).toBe(1);
  });

  it("panel:shown sets shownAt; panel:hidden clears it", async () => {
    vi.spyOn(Date, "now").mockReturnValue(1234);
    renderHook(() => usePanelFeed());
    await ready();
    expect(usePanelStore.getState().shownAt).toBeNull();
    events.emit("panel:shown", null);
    expect(usePanelStore.getState().shownAt).toBe(1234);
    events.emit("panel:hidden", null);
    expect(usePanelStore.getState().shownAt).toBeNull();
  });

  it("removes every listener on unmount, StrictMode double mount included", async () => {
    const { unmount } = renderHook(() => usePanelFeed(), { wrapper: StrictMode });
    await vi.waitFor(() => {
      for (const name of ["panel:will-show", "panel:shown", "health:update", "panel:hidden"]) {
        expect(events.count(name)).toBe(1);
      }
    });
    unmount();
    for (const name of ["panel:will-show", "panel:shown", "health:update", "panel:hidden"]) {
      expect(events.count(name)).toBe(0);
    }
  });
});
