import { useMemo } from "react";
import { createTranslator, pickLocale } from "@/lib/i18n";

type Props = {
  /** Preferred languages, most preferred first. Defaults to the WebView's list. */
  languages?: readonly string[];
};

/** M0 placeholder content. SPEC-0002 turns this into the menu bar panel. */
export function PanelApp({ languages = navigator.languages }: Props) {
  const t = useMemo(() => createTranslator(pickLocale(languages)), [languages]);
  return (
    <main className="flex flex-col gap-1 p-4">
      <h1 className="text-lg font-semibold">{t("app.name")}</h1>
      <p className="text-[var(--bb-muted)]">{t("panel.placeholder")}</p>
    </main>
  );
}
