import { invoke } from "@tauri-apps/api/core";
import { useMemo, useRef } from "react";
import { usePanel } from "@/hooks/use-panel";
import { createTranslator, pickLocale } from "@/lib/i18n";

type Props = {
  /** Preferred languages, most preferred first. Defaults to the WebView's list. */
  languages?: readonly string[];
};

/**
 * The menu bar panel (SPEC-0002 §3.8). The window is transparent: the card,
 * its arrow and its shadow are drawn here, inside the margins Rust leaves.
 */
export function PanelApp({ languages = navigator.languages }: Props) {
  const t = useMemo(() => createTranslator(pickLocale(languages)), [languages]);
  const containerRef = useRef<HTMLDivElement>(null);
  const cardRef = useRef<HTMLElement>(null);
  const arrowX = usePanel(containerRef, cardRef);

  return (
    <div ref={containerRef} tabIndex={-1} className="panel-root">
      <div className="panel-arrow-track" aria-hidden="true">
        {arrowX !== null && (
          <div
            className="panel-arrow"
            data-testid="panel-arrow"
            style={{ left: `${arrowX}px`, transform: "translateX(-50%)" }}
          />
        )}
      </div>
      <main ref={cardRef} className="panel-card">
        <h1 className="text-lg font-semibold">{t("app.name")}</h1>
        <p className="panel-muted">{t("panel.placeholder")}</p>
        <button
          type="button"
          className="panel-button"
          onClick={() =>
            invoke("quit_breathbar").catch((error: unknown) =>
              console.error("quit_breathbar failed", error),
            )
          }
        >
          {t("panel.quit")}
        </button>
      </main>
    </div>
  );
}
