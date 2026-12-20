import { useCallback, useRef, useState } from "react";

/** Calls within this long of a sent command are ignored (double clicks). */
export const OPEN_GUARD_MS = 1_000;

export type OpenTarget = {
  /** Sends the open command, unless one was sent less than 1 s ago. */
  trigger(): void;
  /** The last command was rejected; cleared by a later success or a remount. */
  failed: boolean;
};

/**
 * The shared guard and failure state for the open commands (SPEC-0010 §3.6,
 * SPEC-0012 §3.4/§3.7): `open` is the call, e.g.
 * `() => openSystemSettings("storage")`. Never throws; a rejection logs
 * `console.error`. Local state, so the home-view remount resets it.
 */
export function useOpenTarget(open: () => Promise<unknown>): OpenTarget {
  const [failed, setFailed] = useState(false);
  const lastSent = useRef<number | null>(null);
  const openRef = useRef(open);
  openRef.current = open;

  const trigger = useCallback(() => {
    const now = Date.now();
    if (lastSent.current !== null && now - lastSent.current < OPEN_GUARD_MS) return;
    lastSent.current = now;
    let result: Promise<unknown>;
    try {
      result = Promise.resolve(openRef.current());
    } catch (error) {
      result = Promise.reject(error);
    }
    result.then(
      () => setFailed(false),
      (error: unknown) => {
        console.error("open target: the command failed", error);
        setFailed(true);
      },
    );
  }, []);

  return { trigger, failed };
}
