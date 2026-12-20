import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { type RefObject, useEffect, useState } from "react";

/** Payload of `panel:will-show` (SPEC-0002 §3.7). */
export type WillShow = { arrowX: number | null };

/**
 * Wires the panel to Rust (SPEC-0002 §3.8):
 * - `panel:will-show` → arrow position; `panel:shown` → focus the container;
 * - Esc hides the panel, Cmd-Q quits;
 * - the card's border-box height is reported to Rust, at most once per frame.
 * Returns the arrow's x (tip, from the card's left border edge), or null.
 */
export function usePanel(
  containerRef: RefObject<HTMLElement | null>,
  cardRef: RefObject<HTMLElement | null>,
): number | null {
  const [arrowX, setArrowX] = useState<number | null>(null);

  // Rust events. StrictMode-safe: a cancelled effect unlistens as soon as it can.
  useEffect(() => {
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];
    const add = (p: Promise<UnlistenFn>) =>
      p.then(
        (unlisten) => (cancelled ? unlisten() : unlisteners.push(unlisten)),
        (error: unknown) => console.error("panel: listen failed", error),
      );
    add(listen<WillShow>("panel:will-show", (event) => setArrowX(event.payload.arrowX)));
    add(
      listen("panel:shown", () => {
        containerRef.current?.focus({ preventScroll: true });
      }),
    );
    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, [containerRef]);

  // Keyboard: Esc hides, Cmd-Q quits (there is no app menu).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        invoke("hide_panel").catch((error: unknown) => console.error("hide_panel failed", error));
      } else if (event.metaKey && event.key.toLowerCase() === "q") {
        event.preventDefault();
        invoke("quit_breathbar").catch((error: unknown) =>
          console.error("quit_breathbar failed", error),
        );
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  // Height: report the card's border-box height, coalesced to one call per frame.
  useEffect(() => {
    const card = cardRef.current;
    if (!card) return;
    let frame = 0;
    let latest = 0;
    const observer = new ResizeObserver((entries) => {
      const size = entries[entries.length - 1]?.borderBoxSize?.[0];
      if (!size) return;
      latest = size.blockSize;
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        invoke("set_panel_height", { height: Math.ceil(latest) }).catch((error: unknown) =>
          console.error("set_panel_height failed", error),
        );
      });
    });
    observer.observe(card, { box: "border-box" });
    return () => {
      observer.disconnect();
      if (frame) cancelAnimationFrame(frame);
    };
  }, [cardRef]);

  return arrowX;
}
