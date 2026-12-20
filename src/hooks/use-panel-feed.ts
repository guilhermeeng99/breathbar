import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { getSnapshot, isPanelSnapshot } from "@/lib/ipc";
import { loadSettings } from "@/lib/settings";
import { usePanelStore } from "@/stores/panel-store";
import { useSettingsStore } from "@/stores/settings-store";

function fetchSnapshot() {
  const { accept, fail } = usePanelStore.getState();
  getSnapshot().then(accept, fail);
}

/**
 * A suspended panel may hear `settings:changed` late, so it also re-reads the
 * settings before showing (SPEC-0013 §3.9). The revision rule makes the event
 * and this re-read order-independent; a degraded read changes nothing.
 */
function refreshSettings() {
  loadSettings().then((view) => {
    if (view.revision >= 0) useSettingsStore.getState().receive(view);
  });
}

function onWillShow() {
  refreshSettings();
  fetchSnapshot();
}

/**
 * The panel's data feed (SPEC-0009 §3.3), registered once in `PanelApp`:
 * - on mount and on `panel:will-show` → `get_snapshot`; on `panel:will-show`
 *   also `get_settings` (SPEC-0013 §3.9);
 * - `health:update` (only while open) → guard → store;
 * - `panel:shown` / `panel:hidden` → `shownAt` (sections that mount after the
 *   event still know when the panel opened); `panel:hidden` → home-view reset.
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
    add(listen("panel:will-show", onWillShow));
    add(
      listen<unknown>("health:update", (event) => {
        if (isPanelSnapshot(event.payload)) {
          usePanelStore.getState().accept(event.payload);
        } else {
          console.error("panel feed: invalid health:update dropped", event.payload);
        }
      }),
    );
    add(listen("panel:shown", () => usePanelStore.getState().setShown(true)));
    add(
      listen("panel:hidden", () => {
        const { setShown, resetView } = usePanelStore.getState();
        setShown(false);
        resetView();
      }),
    );
    fetchSnapshot();
    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, []);
}
