import { type EventCallback, listen } from "@tauri-apps/api/event";
import { act, render } from "@testing-library/react";
import { StrictMode } from "react";
import { vi } from "vitest";
import { PanelApp } from "@/app/panel-app";
import type { Sections } from "@/app/panel-shell";
import type { Locale, Translate } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import type { PanelSnapshot } from "@/lib/ipc";
import okJson from "@/test/fixtures/snapshot-ok.json";
import strainedJson from "@/test/fixtures/snapshot-strained.json";
import criticalJson from "@/test/fixtures/snapshot-critical-long.json";
import noStorageJson from "@/test/fixtures/snapshot-no-storage.json";

export const fixtures = {
  "snapshot-ok": okJson as PanelSnapshot,
  "snapshot-strained": strainedJson as PanelSnapshot,
  "snapshot-critical-long": criticalJson as PanelSnapshot,
  "snapshot-no-storage": noStorageJson as PanelSnapshot,
};

/** Captures `listen` handlers so tests can emit Rust events. */
export function captureListeners() {
  const handlers = new Map<string, Set<EventCallback<unknown>>>();
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    const set = handlers.get(name) ?? new Set();
    // One wrapper per registration: the same function may be listened twice.
    const entry: EventCallback<unknown> = (event) => (handler as EventCallback<unknown>)(event);
    set.add(entry);
    handlers.set(name, set);
    return () => set.delete(entry);
  });
  return {
    handlers,
    count: (name: string) => handlers.get(name)?.size ?? 0,
    emit(name: string, payload: unknown) {
      act(() => {
        for (const h of handlers.get(name) ?? []) h({ event: name, id: 1, payload });
      });
    },
  };
}

type Options = { locale?: Locale; translate?: Translate; sections?: Sections; strict?: boolean };

export function renderPanel({ locale = "en", translate, sections, strict }: Options = {}) {
  const tree = (
    <LocaleProvider locale={locale} translate={translate}>
      <PanelApp sections={sections} />
    </LocaleProvider>
  );
  return render(strict ? <StrictMode>{tree}</StrictMode> : tree);
}
