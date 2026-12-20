import { create } from "zustand";
import type { PanelSnapshot } from "@/lib/ipc";

export type PanelStatus = "loading" | "ready" | "error";

export type PanelStore = {
  snapshot: PanelSnapshot | null;
  status: PanelStatus;
  /** Bumped on every hide: the panel view remounts at home (SPEC-0009 §3.7). */
  viewEpoch: number;
  accept: (snapshot: PanelSnapshot | null) => void;
  /** `get_snapshot` rejected. */
  fail: (error?: unknown) => void;
  resetView: () => void;
};

/**
 * The panel's one store (SPEC-0009 §3.3). Sections read it through selectors;
 * a selector that returns a new object must use `useShallow`.
 */
export const usePanelStore = create<PanelStore>()((set, get) => ({
  snapshot: null,
  status: "loading",
  viewEpoch: 0,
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
  resetView: () => set((s) => ({ viewEpoch: s.viewEpoch + 1 })),
}));

/** The store's starting state, for tests and the browser preview. */
export function resetPanelStore() {
  usePanelStore.setState({ snapshot: null, status: "loading", viewEpoch: 0 });
}
