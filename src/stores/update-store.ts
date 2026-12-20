import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { create } from "zustand";
import { getUpdateStatus, parseStamped, type UpdateStatus } from "@/lib/update";

export type UpdateStore = {
  /** `null` until the first `get_update_status` answers. */
  status: UpdateStatus | null;
  /** Rust's `seq` of `status`; `null` before the first stamped value. */
  seq: number | null;
  /**
   * Takes a status. With a `seq` (everything from Rust), anything at or below
   * the stored one is dropped: a `get_update_status` reply that lost the race
   * with a newer `update:changed` must not overwrite it (`ready` is sticky).
   * Without one (tests, previews) it is taken as is.
   */
  receive: (status: UpdateStatus, seq?: number) => void;
};

/** The updater's status as Rust last reported it (SPEC-0022 §3.7). */
export const useUpdateStore = create<UpdateStore>()((set, get) => ({
  status: null,
  seq: null,
  receive: (status, seq) => {
    const held = get().seq;
    if (seq === undefined) set({ status });
    else if (held === null || seq > held) set({ status, seq });
  },
}));

export const selectUpdateStatus = (s: UpdateStore) => s.status;

/** Tests: back to the pre-bootstrap state. */
export function resetUpdateStore() {
  useUpdateStore.setState({ status: null, seq: null });
}

function refresh() {
  getUpdateStatus().then((stamped) => {
    if (stamped !== null) useUpdateStore.getState().receive(stamped.status, stamped.seq);
  });
}

/**
 * The status feed, mounted once per WebView (panel footer, Settings group):
 * bootstrap `get_update_status`, the `update:changed` listener, and a re-read
 * on `panel:will-show` (a hidden panel may miss events, SPEC-0013 §3.9).
 * The bootstrap read waits for both listeners, so no event falls between
 * the read and the subscription. StrictMode-safe: a cancelled effect unlistens as soon as it can.
 */
export function useUpdateFeed() {
  useEffect(() => {
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];
    const add = (p: Promise<UnlistenFn>) =>
      p.then(
        (unlisten) => {
          if (cancelled) unlisten();
          else unlisteners.push(unlisten);
        },
        (error: unknown) => console.error("update feed: listen failed", error),
      );
    Promise.all([
      add(
        listen<unknown>("update:changed", (event) => {
          const stamped = parseStamped(event.payload);
          if (stamped !== null) useUpdateStore.getState().receive(stamped.status, stamped.seq);
          else console.error("update feed: invalid update:changed dropped", event.payload);
        }),
      ),
      add(listen("panel:will-show", refresh)),
    ]).then(() => {
      if (!cancelled) refresh();
    });
    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, []);
}
