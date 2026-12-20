/**
 * Browser preview (SPEC-0009 §3.4), dev server only: `main.tsx` imports it
 * behind `import.meta.env.DEV`, so the production bundle never contains it.
 *   http://localhost:1420/?fixture=snapshot-strained&text=xlarge&lang=en
 */
import { mockIPC } from "@tauri-apps/api/mocks";
import { createElement, StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { PanelApp } from "@/app/panel-app";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import type { PanelSnapshot } from "@/lib/ipc";
import { applyTextSize, isTextSize } from "@/lib/text-size";
import { usePanelStore } from "@/stores/panel-store";

const fixtures = import.meta.glob<PanelSnapshot>("../test/fixtures/*.json", { import: "default" });

export async function startPreview(root: HTMLElement) {
  const params = new URLSearchParams(window.location.search);
  const name = params.get("fixture") ?? "snapshot-strained";
  const load = fixtures[`../test/fixtures/${name}.json`];
  const snapshot = load ? await load() : null;
  if (!snapshot) console.error(`preview: unknown fixture "${name}"`);
  const text = params.get("text");
  applyTextSize(isTextSize(text) ? text : "normal");
  const locale: Locale = params.get("lang") === "en" ? "en" : "pt-BR";

  // No Rust here: answer the panel's commands and events locally.
  mockIPC((cmd) => (cmd === "get_snapshot" ? snapshot : null), { shouldMockEvents: true });
  usePanelStore.getState().accept(snapshot);

  createRoot(root).render(
    createElement(
      StrictMode,
      null,
      createElement(LocaleProvider, { locale, children: createElement(PanelApp) }),
    ),
  );
}
