import { vi } from "vitest";

/**
 * A controllable ResizeObserver for jsdom, which does no layout.
 * `trigger(height, target?)` calls every active observer with one entry of
 * that border-box block size (for `target`, when given). A `target` that no
 * observer observes gets no callback, as in a browser.
 */
export function mockResizeObserver() {
  const callbacks = new Set<ResizeObserverCallback>();
  const observed = new Set<Element>();
  class MockResizeObserver {
    constructor(private readonly callback: ResizeObserverCallback) {}
    observe(target: Element) {
      callbacks.add(this.callback);
      observed.add(target);
    }
    unobserve() {}
    disconnect() {
      callbacks.delete(this.callback);
    }
  }
  vi.stubGlobal("ResizeObserver", MockResizeObserver);
  return {
    observed,
    trigger(height: number, target?: Element) {
      if (target && !observed.has(target)) return;
      const entry = { target, borderBoxSize: [{ blockSize: height, inlineSize: 360 }] };
      for (const callback of callbacks) {
        callback([entry as unknown as ResizeObserverEntry], {} as ResizeObserver);
      }
    },
  };
}
