import { invoke } from "@tauri-apps/api/core";
import { act, screen } from "@testing-library/react";
import { vi } from "vitest";
import type { AppRowDto, AppsDto, PanelSnapshot, ReasonDto } from "@/lib/ipc";
import { usePanelStore } from "@/stores/panel-store";
import { fixtures } from "@/test/render-panel";
import { apps, MB, row } from "@/test/top-apps-data";

/** SPEC-0014 test data: quittable rows and a scripted `quit_app`. */
export function quittable(key: string, extra: Partial<AppRowDto> = {}): AppRowDto {
  return row(key, 100 * MB, 1, { canQuit: true, ...extra });
}

export function readyApps(rows: AppRowDto[], quitRunning?: string[]): AppsDto {
  const keys = rows.map((r) => r.key);
  return { status: "ready", ...apps({ rows, memoryOrder: keys, cpuOrder: keys, quitRunning }) };
}

export function snapshotWith(seq: number, dto: AppsDto, reasons: ReasonDto[] = []): PanelSnapshot {
  const health = { verdict: reasons.length ? "strained" : "ok", sinceUnix: 1, reasons } as const;
  return { ...fixtures["snapshot-ok"], seq, health, apps: dto };
}

export const accept = (s: PanelSnapshot) => act(() => usePanelStore.getState().accept(s));

/** SPEC-0025: the Memory or the Processor card (English catalog), by its heading. */
export function card(dim: "memory" | "cpu"): HTMLElement {
  return screen.getByRole("region", { name: dim === "memory" ? "Memory" : "Processor" });
}

/** Row `key`'s item in card `dim` (an app can be in both cards). */
export function rowIn(dim: "memory" | "cpu", key: string): HTMLElement {
  return card(dim).querySelector(`li[data-key="${key}"]`) as HTMLElement;
}

/** `quit_app` answers with `reply` (a value or a rejection); records calls. */
export function mockQuit(reply: () => Promise<unknown>) {
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === "get_app_icons") {
      return Object.fromEntries((args as { keys: string[] }).keys.map((k) => [k, null]));
    }
    if (cmd === "quit_app") return reply();
    return null;
  });
  return () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "quit_app");
}
