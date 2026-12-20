import { isTauri } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { PanelApp } from "@/app/panel-app";
import { LocaleProvider } from "@/lib/i18n-context";
import { loadLocale } from "@/lib/locale";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element missing from index.html");

if (import.meta.env.DEV && !isTauri()) {
  // Browser preview (SPEC-0009 §3.4): dev server only, never in the bundle.
  const { startPreview } = await import("@/dev/preview");
  await startPreview(root);
} else {
  // The locale is loaded once, before the first render (SPEC-0006 §3.9): no
  // effect fetches it, so StrictMode's double effects cannot call it twice and
  // the text never flashes in the wrong language.
  const locale = await loadLocale();
  createRoot(root).render(
    <StrictMode>
      <LocaleProvider locale={locale}>
        <PanelApp />
      </LocaleProvider>
    </StrictMode>,
  );
}
