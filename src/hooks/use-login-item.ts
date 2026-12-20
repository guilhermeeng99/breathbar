import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { getLoginItem, isLoginState, type LoginState, openLoginItemsSettings, setLoginItem } from "@/lib/login-item";

export type LoginItem = {
  state: LoginState;
  /** A change is in flight, or macOS has not been read yet (the switch is disabled). */
  busy: boolean;
  /** The last change failed; cleared by the next successful one. */
  error: boolean;
  /** Failures since the last success: the error line's `key`, so each one is announced again. */
  failures: number;
  toggle: () => void;
  openSettings: () => void;
};

/**
 * The launch-at-login switch's state (SPEC-0016 §3.10). Read on mount, on the
 * window's `focus` (the user may come back from System Settings) and on
 * `login-item:changed` (the other window changed it). Until the first read
 * answers the switch is busy, so it never acts on a guessed "off". A read
 * that started before a change or an event is dropped when it answers late
 * (`get_login_item` is not serialised with `set_login_item` in Rust).
 */
export function useLoginItem(): LoginItem {
  const [state, setState] = useState<LoginState>("off");
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failures, setFailures] = useState(0);
  const busyRef = useRef(false);
  const loadedRef = useRef(false);
  const stateRef = useRef<LoginState>("off");
  stateRef.current = state;
  /** Bumped by every change and event: older reads are stale. */
  const generation = useRef(0);

  const read = useCallback(() => {
    const at = generation.current;
    const apply = (next: LoginState) => {
      if (generation.current === at && !busyRef.current) setState(next);
      loadedRef.current = true;
      setLoaded(true);
    };
    getLoginItem().then(apply, (e: unknown) => {
      console.error("get_login_item failed", e);
      apply("unavailable");
    });
  }, []);

  useEffect(() => {
    read();
    window.addEventListener("focus", read);
    let unlisten: (() => void) | undefined;
    let gone = false;
    listen<unknown>("login-item:changed", (event) => {
      if (isLoginState(event.payload)) {
        generation.current += 1;
        setState(event.payload);
      } else console.error("login item: invalid login-item:changed dropped", event.payload);
    }).then(
      (fn) => {
        if (gone) fn();
        else unlisten = fn;
      },
      (e: unknown) => console.error("login item: listen failed", e),
    );
    return () => {
      gone = true;
      window.removeEventListener("focus", read);
      unlisten?.();
    };
  }, [read]);

  const toggle = useCallback(() => {
    if (busyRef.current || !loadedRef.current) return;
    busyRef.current = true;
    generation.current += 1;
    setBusy(true);
    setLoginItem(stateRef.current !== "on")
      .then(
        (next) => {
          setState(next);
          setFailures(0);
        },
        (e: unknown) => {
          console.error("set_login_item failed", e);
          setFailures((n) => n + 1);
        },
      )
      .finally(() => {
        generation.current += 1;
        busyRef.current = false;
        setBusy(false);
      });
  }, []);

  const openSettings = useCallback(() => {
    openLoginItemsSettings().catch((e: unknown) => console.error("open_login_items_settings failed", e));
  }, []);

  return { state, busy: busy || !loaded, error: failures > 0, failures, toggle, openSettings };
}
