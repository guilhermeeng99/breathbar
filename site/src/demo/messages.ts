import type { PanelSnapshot } from "@/lib/ipc";
import { isSceneName, type SceneName } from "./scenes";

/** What the panel frame tells the page (same origin only). */
export type FromDemo =
  | { source: "breathbar-demo"; type: "height"; height: number }
  | { source: "breathbar-demo"; type: "snapshot"; scene: SceneName; snapshot: PanelSnapshot }
  /** A button that leaves the panel in the app ("Activity Monitor", …). */
  | { source: "breathbar-demo"; type: "outside"; command: string };

/** What the page tells the panel frame. */
export type ToDemo = { source: "breathbar-page"; type: "scene"; scene: SceneName };

function hasSource(data: unknown, source: string): data is Record<string, unknown> {
  return typeof data === "object" && data !== null && (data as { source?: unknown }).source === source;
}

export function isToDemo(data: unknown): data is ToDemo {
  return hasSource(data, "breathbar-page") && data.type === "scene" && isSceneName(data.scene);
}

export function isFromDemo(data: unknown): data is FromDemo {
  return hasSource(data, "breathbar-demo");
}
