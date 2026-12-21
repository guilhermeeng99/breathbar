import { invoke } from "@tauri-apps/api/core";
import { act, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PanelSnapshot, UsageDto } from "@/lib/ipc";
import { resetAppIconsStore } from "@/stores/app-icons-store";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { resetQuitStore } from "@/stores/quit-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

const GIB = 2 ** 30;

beforeEach(() => {
  resetPanelStore();
  resetAppIconsStore();
  resetQuitStore();
  captureListeners();
  mockResizeObserver();
  vi.mocked(invoke).mockImplementation(async () => null);
});

function accept(usage: Partial<UsageDto>, seq = 1) {
  const base = fixtures["snapshot-ok"] as PanelSnapshot;
  const snapshot: PanelSnapshot = { ...base, seq, usage: { ...base.usage, ...usage } };
  act(() => usePanelStore.getState().accept(snapshot));
}

const region = (name: string) => screen.getByRole("region", { name });
const figure = (name: string) => region(name).querySelector(".bb-usage") as HTMLElement;
const used = (name: string) => figure(name).querySelector(".bb-usage-used") as HTMLElement;

describe("card header used / total (SPEC-0025 §3.2)", () => {
  it("Memory and Processor show used / total in English, read with units and level", () => {
    renderPanel();
    accept({ memoryUsedBytes: 8.8 * GIB, memoryTotalBytes: 16 * GIB, memoryLevel: "ok", cpuPct: 23.4, cpuLevel: "ok" });
    expect(figure("Memory").querySelector("[aria-hidden='true']")).toHaveTextContent("8.8 GB / 16.0 GB");
    expect(within(region("Memory")).getByText("8.8 gigabytes of 16.0 gigabytes used, All good")).toHaveClass(
      "sr-only",
    );
    expect(figure("Processor").querySelector("[aria-hidden='true']")).toHaveTextContent("23% / 100%");
    expect(within(region("Processor")).getByText("23% of the processor in use, All good")).toHaveClass("sr-only");
  });

  it("pt-BR: decimal comma and Portuguese sentence", () => {
    renderPanel({ locale: "pt-BR" });
    accept({ memoryUsedBytes: 12.4 * GIB, memoryTotalBytes: 16 * GIB, memoryLevel: "strained", cpuPct: 91, cpuLevel: "critical" });
    expect(figure("Memória").querySelector("[aria-hidden='true']")).toHaveTextContent("12,4 GB / 16,0 GB");
    expect(within(region("Memória")).getByText("12,4 gigabytes de 16,0 gigabytes em uso, Pesado")).toBeInTheDocument();
    expect(within(region("Processador")).getByText("91% do processador em uso, Crítico")).toBeInTheDocument();
  });

  it("colours each figure by its own level", () => {
    renderPanel();
    accept({ memoryLevel: "critical", cpuLevel: "strained" });
    expect(used("Memory")).toHaveClass("text-level-critical");
    expect(used("Processor")).toHaveClass("text-level-strained");
    accept({ memoryLevel: "ok", cpuLevel: "ok" }, 2);
    expect(used("Memory")).toHaveClass("text-level-ok");
    expect(used("Processor")).toHaveClass("text-level-ok");
  });

  it("shows nothing before the first snapshot", () => {
    renderPanel();
    expect(document.querySelector(".bb-usage")).toBeNull();
  });
});
