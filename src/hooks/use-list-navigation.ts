import { type KeyboardEvent, useCallback } from "react";

const KEYS = new Set(["ArrowDown", "ArrowUp", "Home", "End"]);

/**
 * Arrow-key navigation inside one list (SPEC-0009 §3.7, NFR-5). Put the
 * returned handler on the element marked `data-nav-list`; its focusable
 * `[data-nav-item]` descendants are the stops. ArrowDown/ArrowUp move by one
 * with no wrap, Home/End go to the ends. `preventDefault` only when focus
 * moves; Tab leaves the list as usual.
 */
export function onListKeyDown(event: KeyboardEvent<HTMLElement>) {
  if (!KEYS.has(event.key) || event.altKey || event.metaKey || event.ctrlKey) return;
  const list = event.currentTarget;
  const items = [...list.querySelectorAll<HTMLElement>("[data-nav-item]")];
  if (items.length === 0) return;
  const active = document.activeElement;
  const index = items.findIndex((item) => item === active || item.contains(active));
  let next = index;
  switch (event.key) {
    case "ArrowDown":
      next = index < 0 ? 0 : Math.min(index + 1, items.length - 1);
      break;
    case "ArrowUp":
      next = index < 0 ? 0 : Math.max(index - 1, 0);
      break;
    case "Home":
      next = 0;
      break;
    case "End":
      next = items.length - 1;
      break;
  }
  if (next === index) return;
  event.preventDefault();
  items[next]?.focus();
}

/** The handler for a `data-nav-list` element, as a stable callback. */
export function useListNavigation() {
  return useCallback((event: KeyboardEvent<HTMLElement>) => onListKeyDown(event), []);
}
