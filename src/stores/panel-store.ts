import { create } from "zustand";
import type { PanelSnapshot } from "@/lib/ipc";
import { useQuitStore } from "@/stores/quit-store";

export type PanelStatus = "loading" | "ready" | "error";

export type PanelStore = {
  snapshot: PanelSnapshot | null;
  status: PanelStatus;
  /** Bumped on every hide: the panel view remounts at home (SPEC-0009 §3.7). */
  viewEpoch: number;
  /** `Date.now()` of the last `panel:shown`; null while hidden or before the first open. */
  shownAt: number | null;
  /**
   * The pointer, or the keyboard focus on a control, is in the panel: no
   * reason line may move the layout meanwhile (SPEC-0029 §3.3).
   */
  pointerInside: boolean;
  focusInside: boolean;
  setInside: (inside: Partial<Pick<PanelStore, "pointerInside" | "focusInside">>) => void;
  accept: (snapshot: PanelSnapshot | null) => void;
  /** `get_snapshot` rejected. */
  fail: (error?: unknown) => void;
  resetView: () => void;
  /** `panel:shown` → now; `panel:hidden` → null. */
  setShown: (shown: boolean) => void;
};

/**
 * The panel's one store (SPEC-0009 §3.3). Sections read it through selectors;
 * a selector that returns a new object must use `useShallow`.
 */
export const usePanelStore = create<PanelStore>()((set, get) => ({
  snapshot: null,
  status: "loading",
  viewEpoch: 0,
  shownAt: null,
  pointerInside: false,
  focusInside: false,
  // Called on every pointer move; an equal value notifies nobody.
  setInside: (inside) => {
    const { pointerInside, focusInside } = { ...get(), ...inside };
    if (pointerInside !== get().pointerInside || focusInside !== get().focusInside) set(inside);
  },
  accept: (snapshot) => {
    // null = no report yet: stay as we are.
    if (snapshot === null) return;
    const current = get().snapshot;
    // An equal seq is the same data; a lower one is an older reply.
    if (current !== null && snapshot.seq <= current.seq) return;
    set({ snapshot, status: "ready" });
    const rows = snapshot.apps.status === "ready" ? snapshot.apps.rows : [];
    useQuitStore.getState().closeMissing(new Set(rows.map((r) => r.key)));
  },
  fail: (error) => {
    if (get().snapshot === null) {
      console.error("panel: get_snapshot failed", error);
      set({ status: "error" });
    } else {
      // Keep the stale-but-valid panel on screen.
      console.error("panel: get_snapshot failed, keeping the last snapshot", error);
    }
  },
  resetView: () => {
    // SPEC-0014 §3.1 item 9: no confirmation survives a hide.
    useQuitStore.getState().reset();
    // A panel hidden under the pointer gets no "leave".
    set((s) => ({ viewEpoch: s.viewEpoch + 1, pointerInside: false, focusInside: false }));
  },
  setShown: (shown) => set({ shownAt: shown ? Date.now() : null }),
}));

/** The store's starting state, for tests and the browser preview. */
export function resetPanelStore() {
  usePanelStore.setState({
    snapshot: null,
    status: "loading",
    viewEpoch: 0,
    shownAt: null,
    pointerInside: false,
    focusInside: false,
  });
}
