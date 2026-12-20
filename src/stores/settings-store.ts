import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { create } from "zustand";
import { DEFAULT_SETTINGS, isSettingsView, type SettingsView } from "@/lib/settings";
import { applyTextSize } from "@/lib/text-size";

export type SettingsStore = {
  view: SettingsView;
  /** Keeps the view with the higher revision (a degraded −1 loses to any real one). */
  receive: (view: SettingsView) => void;
};

/** Until the bootstrap's `loadSettings` lands; replaced by any view. */
const INITIAL: SettingsView = { settings: DEFAULT_SETTINGS, locale: "en", revision: -2 };

/** The settings as Rust last reported them (SPEC-0013 §3.9). */
export const useSettingsStore = create<SettingsStore>()((set, get) => ({
  view: INITIAL,
  receive: (view) => {
    // Two quick changes can arrive out of order: an older revision is dropped.
    if (view.revision < get().view.revision) return;
    set({ view });
  },
}));

export const selectLocale = (s: SettingsStore) => s.view.locale;
export const selectSettings = (s: SettingsStore) => s.view.settings;
export const selectDegraded = (s: SettingsStore) => s.view.revision < 0;

/** `<html lang>`, the window label and the text size, before the first render. */
export function applyDocumentPrefs(
  view: SettingsView,
  label: string,
  root: HTMLElement = document.documentElement,
) {
  root.lang = view.locale;
  root.dataset.window = label;
  applyTextSize(view.settings.textSize, root);
}

/** Keeps `lang` and the text size in step with the store. Returns the unsubscribe. */
export function followDocumentPrefs(root: HTMLElement = document.documentElement): () => void {
  return useSettingsStore.subscribe((state) => {
    root.lang = state.view.locale;
    applyTextSize(state.view.settings.textSize, root);
  });
}

/** Tests: back to the pre-bootstrap state. */
export function resetSettingsStore() {
  useSettingsStore.setState({ view: INITIAL });
}

/**
 * `settings:changed` → store (lives as long as the WebView). Invalid payloads
 * are logged and dropped.
 */
export function listenSettingsChanged(): Promise<UnlistenFn> {
  return listen<unknown>("settings:changed", (event) => {
    if (isSettingsView(event.payload)) {
      useSettingsStore.getState().receive(event.payload);
    } else {
      console.error("settings: invalid settings:changed dropped", event.payload);
    }
  });
}
