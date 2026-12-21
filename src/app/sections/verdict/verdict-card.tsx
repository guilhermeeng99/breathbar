import { elapsed, formatDuration } from "@/lib/duration";
import { useLocale, useT } from "@/lib/i18n-context";
import { verdictSentence } from "@/lib/reasons";
import { usePanelStore } from "@/stores/panel-store";
import { useVerdictAnnouncer } from "./use-verdict-announcer";

/**
 * The verdict (SPEC-0010 §3.6) for VoiceOver only (SPEC-0025 §3.2): the
 * owner removed the visible card, since the menu bar icon already shows the
 * level. The level word stays the panel's `h1`, followed by the main cause
 * and how long, and the polite live region still announces changes. Rendered
 * in SPEC-0009's `verdict` slot only when the store is ready.
 */
export function VerdictCard() {
  const t = useT();
  const locale = useLocale();
  const health = usePanelStore((s) => s.snapshot?.health);
  const atUnix = usePanelStore((s) => s.snapshot?.atUnix);
  const announcement = useVerdictAnnouncer();
  if (!health || atUnix === undefined) return null;

  const level = health.verdict;
  const duration = formatDuration(elapsed(health.sinceUnix, atUnix), t);

  return (
    <section className="verdict-card sr-only" data-level={level} aria-labelledby="verdict-word">
      <h1 id="verdict-word">{t(`tray.level.${level}`)}</h1>
      <p>
        {verdictSentence(health, t, locale)} {t("verdict.since", { duration })}
      </p>
      <p role="status" aria-live="polite" aria-atomic="true">
        {announcement}
      </p>
    </section>
  );
}
