import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { markOs, OS } from "@/lib/os";
import { loadSettings } from "@/lib/settings";
import { Root } from "@/root";
import {
  applyDocumentPrefs,
  followDocumentPrefs,
  listenSettingsChanged,
  useSettingsStore,
} from "@/stores/settings-store";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element missing from index.html");

if (import.meta.env.DEV && !isTauri()) {
  // Browser preview (SPEC-0009 §3.4): dev server only, never in the bundle.
  const { startPreview } = await import("@/dev/preview");
  await startPreview(root);
} else {
  // Everything before the first render (SPEC-0013 §3.9), so StrictMode's
  // double effects can't duplicate any of it and the text never flashes in
  // the wrong language or size. Both windows are hidden at this point.
  const label = getCurrentWindow().label;
  const view = await loadSettings();
  useSettingsStore.getState().receive(view);
  markOs();
  // The browser's own menu (back, reload, save) has no place in an app. macOS
  // stays as it is; development keeps "Inspect" (SPEC-0033 §3.8).
  if (OS !== "macos" && import.meta.env.PROD) {
    document.addEventListener("contextmenu", (event) => event.preventDefault());
  }
  applyDocumentPrefs(view, label);
  followDocumentPrefs();
  listenSettingsChanged().catch((error: unknown) =>
    console.error("settings: listen failed", error),
  );
  createRoot(root).render(
    <StrictMode>
      <Root label={label} />
    </StrictMode>,
  );
}
