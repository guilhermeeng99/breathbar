/**
 * Browser preview (SPEC-0009 §3.4), dev server only: `main.tsx` imports it
 * behind `import.meta.env.DEV`, so the production bundle never contains it.
 *   http://localhost:1420/?fixture=snapshot-strained&text=xlarge&lang=en
 *   http://localhost:1420/?window=settings&lang=en   (layout only; saves fail)
 *   http://localhost:1420/?window=settings&mode=c    (a stored display mode, SPEC-0017)
 *   http://localhost:1420/?window=settings&muted=3   (that many muted apps, SPEC-0015)
 *   http://localhost:1420/?window=settings&page=menubar   (the page it opens on, SPEC-0025)
 *   http://localhost:1420/?window=settings&login=needsApproval   (the login item's state, SPEC-0016)
 *   http://localhost:1420/?fixture=snapshot-scan-ready&lang=pt-BR   (SPEC-0020)
 *   http://localhost:1420/?update=ready            (SPEC-0022: ready | installing | error | idle | devBuild …)
 * It seeds the settings store as `get_settings` would (SPEC-0013 §3.9).
 */
import { mockIPC } from "@tauri-apps/api/mocks";
import { createElement, StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { type Locale, pickLocale } from "@/lib/i18n";
import type { PanelSnapshot } from "@/lib/ipc";
import { isLoginState } from "@/lib/login-item";
import { DEFAULT_SETTINGS, DISPLAY_MODES, type SettingsView } from "@/lib/settings";
import { isTextSize } from "@/lib/text-size";
import type { UpdateStatus } from "@/lib/update";
import { Root } from "@/root";
import { setFirstSettingsPage } from "@/settings-window/settings-app";
import { isPageId } from "@/settings-window/sidebar";
import { usePanelStore } from "@/stores/panel-store";
import { applyDocumentPrefs, followDocumentPrefs, useSettingsStore } from "@/stores/settings-store";

const fixtures = import.meta.glob<PanelSnapshot>("../test/fixtures/*.json", { import: "default" });

export async function startPreview(root: HTMLElement) {
  const params = new URLSearchParams(window.location.search);
  const name = params.get("fixture") ?? "snapshot-strained";
  const load = fixtures[`../test/fixtures/${name}.json`];
  const snapshot = load ? await load() : null;
  if (!snapshot) console.error(`preview: unknown fixture "${name}"`);
  const text = params.get("text");
  const lang = params.get("lang");
  const locale: Locale = lang === "en" || lang === "pt-BR" ? lang : pickLocale(navigator.languages);
  const mode = DISPLAY_MODES.find((m) => m === params.get("mode"));
  const muted = Math.min(100, Math.max(0, Number(params.get("muted")) || 0));
  const label = params.get("window") === "settings" ? "settings" : "main";
  const login = params.get("login");
  const update = previewUpdate(params.get("update"));
  const page = params.get("page");
  if (isPageId(page)) setFirstSettingsPage(page);
  const view: SettingsView = {
    settings: {
      ...DEFAULT_SETTINGS,
      textSize: isTextSize(text) ? text : "normal",
      displayMode: mode ?? DEFAULT_SETTINGS.displayMode,
      language: lang === "en" || lang === "pt-BR" ? lang : "system",
      mutedApps: Array.from({ length: muted }, (_, i) => ({ key: `exe:/preview/${i}`, name: `Docker Desktop ${i + 1}` })),
    },
    locale,
    revision: 0,
  };

  // No Rust here: answer the panel's commands and events locally.
  const replies: Record<string, unknown> = {
    get_snapshot: snapshot,
    get_login_item: isLoginState(login) ? login : "off",
    get_app_info: { version: "0.0.0" },
    // SPEC-0020 §3.4: as in Rust's fixture mode, a rescan is `tooSoon`.
    rescan_storage: { startedAtUnix: (snapshot?.atUnix ?? 0) + 1, outcome: "tooSoon" },
    get_update_status: { ...update, seq: 0 },
  };
  mockIPC((cmd) => replies[cmd] ?? null, { shouldMockEvents: true });
  usePanelStore.getState().accept(snapshot);
  useSettingsStore.getState().receive(view);
  applyDocumentPrefs(view, label);
  followDocumentPrefs();

  createRoot(root).render(createElement(StrictMode, null, createElement(Root, { label })));
}

/** The `?update=` status (SPEC-0022 §3.7); default: idle after a successful check. */
function previewUpdate(name: string | null): UpdateStatus {
  const version = "1.0.1";
  switch (name) {
    case "ready":
      return { state: "ready", version, installError: false };
    case "error":
      return { state: "ready", version, installError: true };
    case "installing":
      return { state: "installing", version };
    case "downloading":
      return { state: "downloading", version };
    case "checking":
      return { state: "checking" };
    case "failed":
      return { state: "idle", last: "failed" };
    case "notBundled":
    case "translocated":
    case "devBuild":
    case "noKey":
      return { state: "unavailable", why: name };
    default:
      return { state: "idle", last: "upToDate" };
  }
}
