import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { create } from "zustand";
import { getUpdateStatus, isUpdateStatus, type UpdateStatus } from "@/lib/update";

export type UpdateStore = {
  /** `null` until the first `get_update_status` answers. */
  status: UpdateStatus | null;
  receive: (status: UpdateStatus) => void;
};

/** The updater's status as Rust last reported it (SPEC-0022 §3.7). */
export const useUpdateStore = create<UpdateStore>()((set) => ({
  status: null,
  receive: (status) => set({ status }),
}));

export const selectUpdateStatus = (s: UpdateStore) => s.status;

/** Tests: back to the pre-bootstrap state. */
export function resetUpdateStore() {
  useUpdateStore.setState({ status: null });
}

function refresh() {
  getUpdateStatus().then((status) => {
    if (status !== null) useUpdateStore.getState().receive(status);
  });
}

/**
 * The status feed, mounted once per WebView (panel footer, Settings group):
 * bootstrap `get_update_status`, the `update:changed` listener, and a re-read
 * on `panel:will-show` (a hidden panel may miss events, SPEC-0013 §3.9).
 * StrictMode-safe: a cancelled effect unlistens as soon as it can.
 */
export function useUpdateFeed() {
  useEffect(() => {
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];
    const add = (p: Promise<UnlistenFn>) =>
      p.then(
        (unlisten) => (cancelled ? unlisten() : unlisteners.push(unlisten)),
        (error: unknown) => console.error("update feed: listen failed", error),
      );
    add(
      listen<unknown>("update:changed", (event) => {
        if (isUpdateStatus(event.payload)) useUpdateStore.getState().receive(event.payload);
        else console.error("update feed: invalid update:changed dropped", event.payload);
      }),
    );
    add(listen("panel:will-show", refresh));
    refresh();
    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, []);
}
