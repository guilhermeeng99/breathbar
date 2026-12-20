import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

let events: ReturnType<typeof captureListeners>;

beforeEach(() => {
  resetPanelStore();
  events = captureListeners();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockResolvedValue(null);
  mockResizeObserver();
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd);

function footer() {
  renderPanel({ locale: "pt-BR" });
  act(() => usePanelStore.getState().accept(fixtures["snapshot-ok"]));
  return screen.getByRole("contentinfo");
}

describe("footer links (AC-7)", () => {
  it.each([
    ["Monitor de Atividade", "open_activity_monitor", undefined],
    ["Ajustes de Armazenamento", "open_system_settings", { pane: "storage" }],
  ] as const)("%s calls its command once per click burst", (label, cmd, args) => {
    const f = footer();
    const button = within(f).getByRole("button", { name: label });
    fireEvent.click(button);
    fireEvent.click(button);
    expect(calls(cmd)).toEqual([args === undefined ? [cmd] : [cmd, args]]);
    expect(f.querySelector("a[href]")).toBeNull();
  });

  it.each([
    ["Monitor de Atividade", "open_activity_monitor"],
    ["Ajustes de Armazenamento", "open_system_settings"],
  ] as const)("a rejection of %s names it in the status line", async (label, cmd) => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockImplementation((c) =>
      c === cmd ? Promise.reject(new Error("notOpened")) : Promise.resolve(null),
    );
    const f = footer();
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    const status = () => within(screen.getByRole("contentinfo")).getByRole("status");
    expect(status()).toBeEmptyDOMElement();
    fireEvent.click(within(f).getByRole("button", { name: label }));
    await vi.waitFor(() => expect(status()).toHaveTextContent(`Não consegui abrir ${label}.`));
    expect(console.error).toHaveBeenCalled();
    events.emit("panel:hidden", null);
    expect(status()).toBeEmptyDOMElement();
  });
});
