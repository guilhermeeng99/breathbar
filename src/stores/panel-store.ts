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
  /** Bumped by `focusStorage()`: the category list scrolls in and takes focus (SPEC-0020 §3.6). */
  storageFocus: number;
  accept: (snapshot: PanelSnapshot | null) => void;
  /** `get_snapshot` rejected. */
  fail: (error?: unknown) => void;
  resetView: () => void;
  /** `panel:shown` → now; `panel:hidden` → null. */
  setShown: (shown: boolean) => void;
  /** The verdict's storage suggestion, when the list has rows. */
  focusStorage: () => void;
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
  storageFocus: 0,
  accept: (snapshot) => {
    // null = no report yet: stay as we are.
    if (snapshot === null) return;
    const current = get().snapshot;
    // An equal seq is the same data; a lower one is an older reply.
    if (current !== null && snapshot.seq <= current.seq) return;
    set({ snapshot, status: "ready" });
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
    set((s) => ({ viewEpoch: s.viewEpoch + 1 }));
  },
  setShown: (shown) => set({ shownAt: shown ? Date.now() : null }),
  focusStorage: () => set((s) => ({ storageFocus: s.storageFocus + 1 })),
}));

/** The store's starting state, for tests and the browser preview. */
export function resetPanelStore() {
  usePanelStore.setState({ snapshot: null, status: "loading", viewEpoch: 0, shownAt: null, storageFocus: 0 });
}
