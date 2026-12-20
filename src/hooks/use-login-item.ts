import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { getLoginItem, isLoginState, type LoginState, openLoginItemsSettings, setLoginItem } from "@/lib/login-item";

export type LoginItem = {
  state: LoginState;
  busy: boolean;
  /** The last change failed; cleared by the next successful one. */
  error: boolean;
  toggle: () => void;
  openSettings: () => void;
};

/**
 * The launch-at-login switch's state (SPEC-0016 §3.10). Read on mount, on the
 * window's `focus` (the user may come back from System Settings) and on
 * `login-item:changed` (the other window changed it).
 */
export function useLoginItem(): LoginItem {
  const [state, setState] = useState<LoginState>("off");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const busyRef = useRef(false);
  const stateRef = useRef<LoginState>("off");
  stateRef.current = state;

  const read = useCallback(() => {
    getLoginItem().then(setState, (e: unknown) => {
      console.error("get_login_item failed", e);
      setState("unavailable");
    });
  }, []);

  useEffect(() => {
    read();
    window.addEventListener("focus", read);
    let unlisten: (() => void) | undefined;
    let gone = false;
    listen<unknown>("login-item:changed", (event) => {
      if (isLoginState(event.payload)) setState(event.payload);
      else console.error("login item: invalid login-item:changed dropped", event.payload);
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
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    setLoginItem(stateRef.current !== "on")
      .then(
        (next) => {
          setState(next);
          setError(false);
        },
        (e: unknown) => {
          console.error("set_login_item failed", e);
          setError(true);
        },
      )
      .finally(() => {
        busyRef.current = false;
        setBusy(false);
      });
  }, []);

  const openSettings = useCallback(() => {
    openLoginItemsSettings().catch((e: unknown) => console.error("open_login_items_settings failed", e));
  }, []);

  return { state, busy, error, toggle, openSettings };
}
