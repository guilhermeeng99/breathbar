import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { type Locale, pickLocale } from "@/lib/i18n";
import { DEFAULT_SETTINGS, type SettingsView } from "@/lib/settings";
import { Root } from "@/root";
import { usePanelStore } from "@/stores/panel-store";
import { applyDocumentPrefs, useSettingsStore } from "@/stores/settings-store";
import { appIcon } from "./app-icons";
import { type FromDemo, isToDemo } from "./messages";
import { createPlayer } from "./player";
import { isSceneName } from "./scenes";
import "./demo.css";

/**
 * The panel frame (SPEC-0028 §3.3): the app's own `Root` with every Rust
 * command answered here. Runs in an iframe, so the app's document-level CSS
 * and keys stay out of the page.
 */
/** `.panel-card` in src/styles/panel.css. */
const CARD_WIDTH = 360;

const params = new URLSearchParams(window.location.search);
const lang = params.get("lang");
const locale: Locale = lang === "en" || lang === "pt-BR" ? lang : pickLocale(navigator.languages);
const first = params.get("scene");

let arrowPlaced = false;
const player = createPlayer(isSceneName(first) ? first : "strained", (snapshot, scene) => {
  emit("health:update", snapshot).catch((error: unknown) => console.error("demo: emit failed", error));
  tell({ source: "breathbar-demo", type: "snapshot", scene, snapshot });
});
let view: SettingsView = { settings: { ...DEFAULT_SETTINGS, language: locale }, locale, revision: 0 };

function tell(message: FromDemo) {
  if (window.parent !== window) window.parent.postMessage(message, window.location.origin);
}

/** The panel's arrow, centred: Rust sends its place when it shows the panel. */
function placeArrow() {
  if (arrowPlaced) return;
  arrowPlaced = true;
  emit("panel:will-show", { arrowX: CARD_WIDTH / 2 }).catch((error: unknown) =>
    console.error("demo: emit failed", error),
  );
}

function setMuted(key: string, muted: boolean): SettingsView {
  const mutedApps = view.settings.mutedApps.filter((m) => m.key !== key);
  if (muted) mutedApps.push({ key, name: key });
  view = { ...view, settings: { ...view.settings, mutedApps }, revision: view.revision + 1 };
  return view;
}

mockIPC(
  (cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>;
    switch (cmd) {
      case "get_snapshot":
        return player.snapshot();
      case "get_settings":
        return view;
      case "get_update_status":
        return { state: "idle", last: "upToDate", seq: 0 };
      case "get_app_icons":
        return Object.fromEntries((args.keys as string[]).map((key) => [key, appIcon(key)]));
      case "set_app_muted":
        return setMuted(String(args.key), args.muted === true);
      case "rescan_storage":
        return player.rescan();
      case "quit_app":
        return player.quit(String(args.key));
      case "set_panel_height":
        tell({ source: "breathbar-demo", type: "height", height: Number(args.height) });
        placeArrow();
        return null;
      case "hide_panel":
        return null;
      default:
        // Everything else opens something outside the panel.
        tell({ source: "breathbar-demo", type: "outside", command: cmd });
        return null;
    }
  },
  { shouldMockEvents: true },
);

window.addEventListener("message", (event) => {
  if (event.origin !== window.location.origin || !isToDemo(event.data)) return;
  usePanelStore.getState().resetView();
  player.play(event.data.scene);
});

// The app focuses its scroll area when it opens; a frame must not take the
// page's focus, so only honour focus calls once the visitor is in the frame.
const focus = HTMLElement.prototype.focus;
HTMLElement.prototype.focus = function (options?: FocusOptions) {
  if (document.hasFocus()) focus.call(this, options);
};

const root = document.getElementById("root");
if (!root) throw new Error("#root element missing from demo/index.html");
usePanelStore.getState().accept(player.snapshot());
useSettingsStore.getState().receive(view);
applyDocumentPrefs(view, "main");
createRoot(root).render(createElement(Root, { label: "main" }));
tell({ source: "breathbar-demo", type: "snapshot", scene: player.scene(), snapshot: player.snapshot() });
