import { fireEvent, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SettingsView } from "@/lib/settings";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { resetSettingsStore } from "@/stores/settings-store";
import { mockMute, seedMuted } from "@/test/mute-data";
import { accept, card, readyApps, rowIn, snapshotWith } from "@/test/quit-data";
import { captureListeners, renderPanel } from "@/test/render-panel";
import { mockResizeObserver } from "@/test/resize-observer";
import { row } from "@/test/top-apps-data";
import { muteErrorKey } from "./mute-toggle";

/** SPEC-0015 AC-11: "Don't notify me about this app" in the panel. */
const YES = "exe:/usr/bin/yes";
const LABEL = "Don't notify me about this app";

// SPEC-0025: the row is in both cards; the tests drive the Memory card.
const li = () => rowIn("memory", YES);
const box = () => within(li()).getByRole("switch", { name: LABEL });

function open() {
  renderPanel();
  accept(snapshotWith(1, readyApps([row(YES, 1, 99)])));
  fireEvent.click(within(card("memory")).getByRole("button", { name: YES }));
}

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
  captureListeners();
  mockResizeObserver();
});

afterEach(() => resetSettingsStore());

describe("MuteToggle (SPEC-0015 AC-11)", () => {
  it("follows mutedApps in the settings store", () => {
    mockMute(async () => null);
    seedMuted([]);
    open();
    expect(box()).not.toBeChecked();
    seedMuted([{ key: YES, name: "yes" }], 1);
    expect(box()).toBeChecked();
  });

  it("the toggle in the other card follows the same setting (SPEC-0025)", () => {
    mockMute(async () => null);
    seedMuted([]);
    open();
    fireEvent.click(within(card("cpu")).getByRole("button", { name: YES }));
    const other = within(rowIn("cpu", YES)).getByRole("switch", { name: LABEL });
    expect(other).not.toBeChecked();
    seedMuted([{ key: YES, name: "yes" }], 1);
    expect(box()).toBeChecked();
    expect(other).toBeChecked();
  });

  it("a change sends one set_app_muted with key and muted, then takes the reply", async () => {
    let answer: (v: SettingsView) => void = () => {};
    const calls = mockMute(() => new Promise((resolve) => (answer = resolve as typeof answer)));
    seedMuted([]);
    open();
    fireEvent.click(box());
    expect(box()).toBeChecked();
    fireEvent.click(box());
    expect(calls()).toEqual([["set_app_muted", { key: YES, muted: true }]]);
    answer(seedMutedView());
    await vi.waitFor(() => expect(box()).toBeChecked());
    expect(within(li()).queryByRole("alert")).toBeNull();
  });

  it.each([
    ["unknown", "This app is no longer open."],
    ["full", "You can mute up to 100 apps. Unmute one in Settings."],
    ["save", "Couldn't save. Try again."],
    ["something else", "Couldn't save. Try again."],
  ])("a %s rejection reverts and says why", async (code, text) => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    mockMute(async () => {
      throw code;
    });
    seedMuted([]);
    open();
    fireEvent.click(box());
    const alert = await within(li()).findByRole("alert");
    expect(alert).toHaveTextContent(text);
    expect(box()).not.toBeChecked();
  });

  it("maps codes to catalog keys", () => {
    expect(muteErrorKey("unknown")).toBe("apps.mute.errorUnknown");
    expect(muteErrorKey("full")).toBe("apps.mute.errorFull");
    expect(muteErrorKey(new Error("x"))).toBe("apps.mute.errorSave");
  });
});

function seedMutedView(): SettingsView {
  return {
    settings: {
      language: "system",
      textSize: "normal",
      displayMode: "a",
      trayMetric: "memory",
      notificationsEnabled: true,
      mutedApps: [{ key: YES, name: "yes" }],
      onboarded: false,
      scanDownloads: false,
      scanNodeModules: false,
      autoCheckUpdates: true,
    },
    locale: "en",
    revision: 1,
  };
}
