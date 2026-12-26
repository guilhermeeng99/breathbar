import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

const system = vi.hoisted(() => ({ os: "macos" }));
vi.mock("@/lib/os", async (original) => ({
  ...(await original<typeof import("@/lib/os")>()),
  get OS() {
    return system.os;
  },
}));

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
  system.os = "macos";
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

/** SPEC-0034 AC-12. */
describe("tools that Linux may not have", () => {
  type Links = { systemMonitor: boolean; diskTool: boolean };

  /** The links of the footer, by their icon: the names follow the system. */
  function shown(os: string, links?: Links): string[] {
    system.os = os;
    renderPanel({ locale: "en" });
    const snapshot = structuredClone(fixtures["snapshot-ok"]);
    if (!snapshot.storage) throw new Error("the fixture has no storage");
    if (links) snapshot.storage.access.links = links;
    act(() => usePanelStore.getState().accept(snapshot));
    const slot = document.querySelector('[data-footer-slot="links"]') as HTMLElement;
    return within(slot)
      .queryAllByRole("button")
      .map((b) => (b.querySelector(".lucide-activity") ? "monitor" : "disk"));
  }

  it.each([
    [{ systemMonitor: true, diskTool: true }, ["monitor", "disk"]],
    [{ systemMonitor: true, diskTool: false }, ["monitor"]],
    [{ systemMonitor: false, diskTool: true }, ["disk"]],
    [{ systemMonitor: false, diskTool: false }, []],
    [undefined, []],
  ] as const)("Linux with %o shows %j", (links, want) => {
    expect(shown("linux", links)).toEqual(want);
  });

  it.each(["macos", "windows"])("%s always shows both", (os) => {
    expect(shown(os)).toEqual(["monitor", "disk"]);
  });

  it("shows none on Linux before the first snapshot", () => {
    system.os = "linux";
    renderPanel({ locale: "en" });
    const slot = document.querySelector('[data-footer-slot="links"]');
    expect(slot?.querySelectorAll("button")).toHaveLength(0);
  });
});
