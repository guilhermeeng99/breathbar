import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { getSnapshot, isPanelSnapshot } from "@/lib/ipc";
import { usePanelStore } from "@/stores/panel-store";

function fetchSnapshot() {
  const { accept, fail } = usePanelStore.getState();
  getSnapshot().then(accept, fail);
}

/**
 * The panel's data feed (SPEC-0009 §3.3), registered once in `PanelApp`:
 * - on mount and on `panel:will-show` → `get_snapshot`;
 * - `health:update` (only while open) → guard → store;
 * - `panel:hidden` → home-view reset.
 * StrictMode-safe: a cancelled effect unlistens as soon as it can.
 */
export function usePanelFeed() {
  useEffect(() => {
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];
    const add = (p: Promise<UnlistenFn>) =>
      p.then(
        (unlisten) => (cancelled ? unlisten() : unlisteners.push(unlisten)),
        (error: unknown) => console.error("panel feed: listen failed", error),
      );
    add(listen("panel:will-show", fetchSnapshot));
    add(
      listen<unknown>("health:update", (event) => {
        if (isPanelSnapshot(event.payload)) {
          usePanelStore.getState().accept(event.payload);
        } else {
          console.error("panel feed: invalid health:update dropped", event.payload);
        }
      }),
    );
    add(listen("panel:hidden", () => usePanelStore.getState().resetView()));
    fetchSnapshot();
    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, []);
}
