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
import healthCpuJson from "@/test/fixtures/snapshot-health-cpu.json";
import healthDiskJson from "@/test/fixtures/snapshot-health-disk.json";
import healthDiskFullJson from "@/test/fixtures/snapshot-health-diskfull.json";
import healthHotJson from "@/test/fixtures/snapshot-health-hot.json";
import healthLongJson from "@/test/fixtures/snapshot-health-long.json";
import healthMemoryJson from "@/test/fixtures/snapshot-health-memory.json";
import appsCpuJson from "@/test/fixtures/snapshot-apps-cpu.json";
import realFreeJson from "@/test/fixtures/snapshot-storage-realfree.json";
import quitJson from "@/test/fixtures/snapshot-quit.json";
import accessJson from "@/test/fixtures/snapshot-access.json";
import scanNeverJson from "@/test/fixtures/snapshot-scan-never.json";
import scanRunningJson from "@/test/fixtures/snapshot-scan-running.json";
import scanReadyJson from "@/test/fixtures/snapshot-scan-ready.json";
import scanFailedJson from "@/test/fixtures/snapshot-scan-failed.json";

export const fixtures = {
  "snapshot-ok": okJson as PanelSnapshot,
  "snapshot-strained": strainedJson as PanelSnapshot,
  "snapshot-critical-long": criticalJson as PanelSnapshot,
  "snapshot-no-storage": noStorageJson as PanelSnapshot,
  // SPEC-0010 §3.3: one state per reason kind.
  "snapshot-health-memory": healthMemoryJson as PanelSnapshot,
  "snapshot-health-cpu": healthCpuJson as PanelSnapshot,
  "snapshot-health-disk": healthDiskJson as PanelSnapshot,
  "snapshot-health-diskfull": healthDiskFullJson as PanelSnapshot,
  "snapshot-health-hot": healthHotJson as PanelSnapshot,
  "snapshot-health-long": healthLongJson as PanelSnapshot,
  "snapshot-apps-cpu": appsCpuJson as PanelSnapshot,
  "snapshot-storage-realfree": realFreeJson as PanelSnapshot,
  // SPEC-0014 §3.2: one row per quit phase, a denied row, an own row of 3 pids.
  "snapshot-quit": quitJson as PanelSnapshot,
  // SPEC-0019 §3.6: three blocked places (two need FDA, Downloads not allowed).
  "snapshot-access": accessJson as PanelSnapshot,
  // SPEC-0020 §3.8: one per scan state; "ready" has 8 rows and 2 blocked places.
  "snapshot-scan-never": scanNeverJson as PanelSnapshot,
  "snapshot-scan-running": scanRunningJson as PanelSnapshot,
  "snapshot-scan-ready": scanReadyJson as PanelSnapshot,
  "snapshot-scan-failed": scanFailedJson as PanelSnapshot,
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
