import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

function isAppInfo(v: unknown): v is { version: string } {
  return typeof v === "object" && v !== null && typeof (v as { version?: unknown }).version === "string";
}

/**
 * The app version from `get_app_info` (SPEC-0016 §3.12), or `null` until it
 * answers and if it fails (the version is then omitted). Used by "Sobre" and
 * the Settings sidebar (SPEC-0025 §3.3).
 */
export function useAppVersion(): string | null {
  const [version, setVersion] = useState<string | null>(null);
  useEffect(() => {
    let gone = false;
    invoke<unknown>("get_app_info").then(
      (info) => {
        if (!isAppInfo(info)) console.error("get_app_info returned an unexpected value", info);
        else if (!gone) setVersion(info.version);
      },
      (e: unknown) => console.error("get_app_info failed", e),
    );
    return () => {
      gone = true;
    };
  }, []);
  return version;
}
