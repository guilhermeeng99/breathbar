import { vi } from "vitest";

/**
 * A controllable ResizeObserver for jsdom, which does no layout.
 * `trigger(height)` calls every active observer with a border-box block size.
 */
export function mockResizeObserver() {
  const callbacks = new Set<ResizeObserverCallback>();
  class MockResizeObserver {
    constructor(private readonly callback: ResizeObserverCallback) {}
    observe() {
      callbacks.add(this.callback);
    }
    unobserve() {}
    disconnect() {
      callbacks.delete(this.callback);
    }
  }
  vi.stubGlobal("ResizeObserver", MockResizeObserver);
  return {
    trigger(height: number) {
      const entry = { borderBoxSize: [{ blockSize: height, inlineSize: 360 }] };
      for (const callback of callbacks) {
        callback([entry as unknown as ResizeObserverEntry], {} as ResizeObserver);
      }
    },
  };
}
