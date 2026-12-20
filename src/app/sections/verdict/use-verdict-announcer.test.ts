import { act, renderHook } from "@testing-library/react";
import { createElement, type ReactNode, StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LocaleProvider } from "@/lib/i18n-context";
import type { Level, PanelSnapshot } from "@/lib/ipc";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { captureListeners, fixtures } from "@/test/render-panel";
import { useVerdictAnnouncer } from "./use-verdict-announcer";

let events: ReturnType<typeof captureListeners>;
let seq = 100;

const BY_LEVEL: Record<Level, PanelSnapshot> = {
  ok: fixtures["snapshot-ok"],
  strained: fixtures["snapshot-health-cpu"],
  critical: fixtures["snapshot-health-memory"],
};

function push(level: Level, base: PanelSnapshot = BY_LEVEL[level]) {
  seq += 1;
  act(() => usePanelStore.getState().accept({ ...base, seq }));
}

function wrapper(strict: boolean) {
  return ({ children }: { children: ReactNode }) => {
    const tree = createElement(LocaleProvider, { locale: "pt-BR", children });
    return strict ? createElement(StrictMode, null, tree) : tree;
  };
}

function mount(strict = false) {
  return renderHook(() => useVerdictAnnouncer(), { wrapper: wrapper(strict) });
}

/** Lets the mocked `listen` promise settle. */
async function settle() {
  await act(async () => {});
}

const CRITICAL = "Agora: Crítico. Falta memória: o Mac está usando o disco como memória extra.";
const STRAINED = "Agora: Pesado. O processador está muito ocupado, e tudo fica mais lento.";

beforeEach(() => {
  vi.useFakeTimers();
  resetPanelStore();
  events = captureListeners();
  seq = 100;
});

afterEach(() => {
  vi.useRealTimers();
});

describe("verdict announcer (AC-14)", () => {
  it("starts empty; the first newer snapshot is a silent baseline", () => {
    const { result } = mount();
    expect(result.current).toBe("");
    push("strained");
    expect(result.current).toBe("");
  });

  it("announces a change at once, the next one at the end of the window", () => {
    const { result } = mount();
    push("strained");
    push("critical");
    expect(result.current).toBe(CRITICAL);
    act(() => vi.advanceTimersByTime(30_000));
    push("strained");
    expect(result.current).toBe(CRITICAL);
    act(() => vi.advanceTimersByTime(29_999));
    expect(result.current).toBe(CRITICAL);
    act(() => vi.advanceTimersByTime(1));
    expect(result.current).toBe(STRAINED);
  });

  it("announces the then-current level when the timer fires", () => {
    const { result } = mount();
    push("strained");
    push("critical");
    act(() => vi.advanceTimersByTime(30_000));
    push("strained");
    act(() => vi.advanceTimersByTime(10_000));
    push("ok");
    act(() => vi.advanceTimersByTime(20_000));
    expect(result.current).toBe("Agora: Tudo certo. Memória, processador e disco estão folgados.");
  });

  it("a change reverted inside the window says nothing", () => {
    const { result } = mount();
    push("strained");
    push("critical");
    act(() => vi.advanceTimersByTime(10_000));
    push("strained");
    act(() => vi.advanceTimersByTime(10_000));
    push("critical");
    act(() => vi.advanceTimersByTime(40_000));
    expect(result.current).toBe(CRITICAL);
    expect(vi.getTimerCount()).toBe(0);
    // The silent timer must not count as an announcement: a change at 61 s
    // is still outside the window opened at 0 s and is announced at once.
    act(() => vi.advanceTimersByTime(1_000));
    push("strained");
    expect(result.current).toBe(STRAINED);
  });

  it("same level with other reasons, or an equal seq, says nothing", () => {
    const { result } = mount();
    push("critical");
    push("critical", fixtures["snapshot-health-hot"]);
    expect(result.current).toBe("");
    act(() => usePanelStore.getState().accept({ ...BY_LEVEL.ok, seq }));
    expect(result.current).toBe("");
    expect(usePanelStore.getState().snapshot?.health.verdict).toBe("critical");
  });

  it("a re-emitted snapshot with a seen seq says nothing (hook guard)", () => {
    const { result } = mount();
    push("strained");
    push("critical");
    expect(result.current).toBe(CRITICAL);
    act(() => vi.advanceTimersByTime(60_000));
    // Bypass accept(): the store emits a different level at the same seq.
    act(() => usePanelStore.setState({ snapshot: { ...BY_LEVEL.ok, seq } }));
    // An unrelated field update re-emits the same snapshot.
    act(() => usePanelStore.getState().resetView());
    expect(result.current).toBe(CRITICAL);
    expect(vi.getTimerCount()).toBe(0);
    // The guard did not swallow the level either: a real newer seq is announced.
    push("strained");
    expect(result.current).toBe(STRAINED);
  });

  it("panel:will-show resets: the next snapshot is a new baseline", async () => {
    const { result } = mount();
    await settle();
    push("strained");
    push("critical");
    expect(result.current).toBe(CRITICAL);
    events.emit("panel:will-show", { arrowX: null });
    expect(result.current).toBe("");
    push("strained");
    expect(result.current).toBe("");
  });

  it("unmount cancels the pending timer", () => {
    const { unmount } = mount();
    push("strained");
    push("critical");
    act(() => vi.advanceTimersByTime(1_000));
    push("strained");
    expect(vi.getTimerCount()).toBe(1);
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("StrictMode leaves one panel:will-show listener", async () => {
    mount(true);
    await settle();
    expect(events.count("panel:will-show")).toBe(1);
  });
});
