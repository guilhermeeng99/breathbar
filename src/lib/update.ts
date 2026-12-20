import { invoke } from "@tauri-apps/api/core";

/** Mirror of Rust's `updater::status` (SPEC-0022 §3.5). Rust owns the updater. */
export type Why = "notBundled" | "translocated" | "devBuild" | "noKey";
export type LastResult = "upToDate" | "failed";
export type UpdateStatus =
  | { state: "unavailable"; why: Why }
  | { state: "idle"; last: LastResult | null }
  | { state: "checking" }
  | { state: "downloading"; version: string }
  | { state: "ready"; version: string; installError: boolean }
  | { state: "installing"; version: string };

export const WHYS: readonly Why[] = ["notBundled", "translocated", "devBuild", "noKey"];

function isObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null;
}

export function isUpdateStatus(v: unknown): v is UpdateStatus {
  if (!isObject(v)) return false;
  switch (v.state) {
    case "unavailable":
      return (WHYS as readonly unknown[]).includes(v.why);
    case "idle":
      return v.last === null || v.last === "upToDate" || v.last === "failed";
    case "checking":
      return true;
    case "downloading":
    case "installing":
      return typeof v.version === "string";
    case "ready":
      return typeof v.version === "string" && typeof v.installError === "boolean";
    default:
      return false;
  }
}

/**
 * The status line's catalog key for an unavailable updater (§3.7). A
 * `switch` with no `default`: a new `Why` fails the type check instead of
 * rendering nothing.
 */
export function unavailableKey(why: Why): string {
  switch (why) {
    case "translocated":
      return "update.unavailable.translocated";
    case "notBundled":
    case "devBuild":
    case "noKey":
      return "update.unavailable.dev";
  }
}

/** `get_update_status`, validated: `null` on a rejection or an invalid value (logged). */
export async function getUpdateStatus(): Promise<UpdateStatus | null> {
  try {
    const v = await invoke<unknown>("get_update_status");
    if (isUpdateStatus(v)) return v;
    console.error("get_update_status returned an unexpected value", v);
  } catch (error: unknown) {
    console.error("get_update_status failed", error);
  }
  return null;
}

/** "Procurar agora" (Settings only). Rejects with `"notReady"`. */
export async function checkForUpdates(): Promise<void> {
  await invoke("check_for_updates");
}

/** "Reiniciar para atualizar". Rejects with `"notReady"` outside `ready`. */
export async function applyUpdate(): Promise<void> {
  await invoke("apply_update");
}
