import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { type RefObject, useEffect, useState } from "react";
import { openSettings } from "@/app/settings-button";
import { isCommand } from "@/lib/shortcut";

/**
 * Payload of `panel:will-show` (SPEC-0002 §3.7). `noTray`: a Linux desktop
 * without tray icons shows the panel as a normal window (SPEC-0033 §3.6).
 */
export type WillShow = { arrowX: number | null; noTray?: boolean };

export type PanelLook = {
  /** The arrow's x (tip, from the card's left border edge), or null. */
  arrowX: number | null;
  noTray: boolean;
};

export type PanelRefs = {
  /** `div.panel-card`. */
  card: RefObject<HTMLElement | null>;
  /** `main.panel-scroll`: zero padding, the focus target on open. */
  scroll: RefObject<HTMLElement | null>;
  /** `div.panel-content`: a stable node inside the scroll area. */
  content: RefObject<HTMLElement | null>;
};

/**
 * The card's natural (uncapped) height (SPEC-0009 §3.5): its border box minus
 * the scroll area's visible height plus the content's full height. Valid
 * because `main.panel-scroll` has no padding.
 */
export function naturalHeight(card: number, scrollClient: number, content: number): number {
  return card - scrollClient + content;
}

/** `<html data-panel="window">` for CSS, only without a tray. */
function markPanel(noTray: boolean) {
  const root = document.documentElement;
  if (noTray) root.dataset.panel = "window";
  else delete root.dataset.panel;
}

/**
 * Wires the panel to Rust (SPEC-0002 §3.8, SPEC-0009 §3.5/§3.7):
 * - `panel:will-show` → arrow position; `panel:shown` → focus the scroll area;
 * - Esc hides the panel, Cmd-Q quits, Cmd-, opens Settings (Ctrl off macOS);
 * - the card's natural height is reported to Rust, at most once per frame.
 */
export function usePanel({ card, scroll, content }: PanelRefs): PanelLook {
  const [arrowX, setArrowX] = useState<number | null>(null);
  const [noTray, setNoTray] = useState(false);

  // Rust events. StrictMode-safe: a cancelled effect unlistens as soon as it can.
  useEffect(() => {
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];
    const add = (p: Promise<UnlistenFn>) =>
      p.then(
        (unlisten) => (cancelled ? unlisten() : unlisteners.push(unlisten)),
        (error: unknown) => console.error("panel: listen failed", error),
      );
    add(
      listen<WillShow>("panel:will-show", ({ payload }) => {
        const without = payload.noTray === true;
        setArrowX(payload.arrowX);
        setNoTray(without);
        markPanel(without);
      }),
    );
    add(
      listen("panel:shown", () => {
        // Page Down and the arrows scroll the body; Esc still reaches document.
        scroll.current?.focus({ preventScroll: true });
      }),
    );
    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, [scroll]);

  // Keyboard: Esc hides, Cmd-Q quits (there is no app menu), Cmd-, opens
  // Settings (SPEC-0013 §3.7).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        invoke("hide_panel").catch((error: unknown) => console.error("hide_panel failed", error));
      } else if (isCommand(event) && event.key === ",") {
        event.preventDefault();
        openSettings();
      } else if (isCommand(event) && event.key.toLowerCase() === "q") {
        event.preventDefault();
        invoke("quit_breathbar").catch((error: unknown) =>
          console.error("quit_breathbar failed", error),
        );
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  // Height: the natural height, coalesced to one call per frame.
  useEffect(() => {
    const cardEl = card.current;
    const scrollEl = scroll.current;
    const contentEl = content.current;
    if (!cardEl || !scrollEl || !contentEl) return;
    const sizes = new Map<Element, number>();
    const size = (el: Element) => sizes.get(el) ?? el.getBoundingClientRect().height;
    let frame = 0;
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const box = entry.borderBoxSize?.[0];
        if (box) sizes.set(entry.target, box.blockSize);
      }
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        // The scroll area's fractional height: `clientHeight` is rounded, and
        // rounding up can leave the window 0.5 px short, which shows a legacy
        // scroll bar, narrows the content and resizes in a loop (SPEC-0012 §8).
        const scrollH = sizes.get(scrollEl) ?? scrollEl.clientHeight;
        const height = naturalHeight(size(cardEl), scrollH, size(contentEl));
        invoke("set_panel_height", { height: Math.ceil(height) }).catch((error: unknown) =>
          console.error("set_panel_height failed", error),
        );
      });
    });
    observer.observe(cardEl, { box: "border-box" });
    // A footer that grows inside a capped card changes neither the card nor
    // the content; only the scroll area shrinks (code review fix).
    observer.observe(scrollEl, { box: "border-box" });
    observer.observe(contentEl, { box: "border-box" });
    return () => {
      observer.disconnect();
      if (frame) cancelAnimationFrame(frame);
    };
  }, [card, scroll, content]);

  return { arrowX, noTray };
}
