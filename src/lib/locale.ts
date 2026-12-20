import { invoke } from "@tauri-apps/api/core";
import { type Locale, pickLocale } from "@/lib/i18n";

/**
 * The app language as Rust picked it (SPEC-0006 §3.9), so the panel and the
 * tray tooltip never disagree. On a rejected call or an unexpected value it
 * logs an error and falls back to `pickLocale` (documented degradation: dev in
 * a browser, broken IPC). Called once, before the first render.
 */
export async function loadLocale(fallback: readonly string[] = navigator.languages): Promise<Locale> {
  try {
    const locale = await invoke<unknown>("get_locale");
    if (locale === "pt-BR" || locale === "en") return locale;
    console.error("get_locale returned an unexpected value", locale);
  } catch (error: unknown) {
    console.error("get_locale failed", error);
  }
  return pickLocale(fallback);
}
