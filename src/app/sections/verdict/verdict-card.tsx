import { Button } from "@/components/ui/button";
import { useOpenTarget } from "@/hooks/use-open-target";
import { elapsed, formatDuration } from "@/lib/duration";
import { useLocale, useT } from "@/lib/i18n-context";
import { type Level, openSystemSettings } from "@/lib/ipc";
import { suggestionFor, verdictSentence } from "@/lib/reasons";
import { usePanelStore } from "@/stores/panel-store";
import { LevelShape } from "./level-shape";
import { QuitSuggestion } from "./quit-suggestion";
import { useVerdictAnnouncer } from "./use-verdict-announcer";

const WORD_COLOUR: Record<Level, string> = {
  ok: "text-fg",
  strained: "text-level-strained",
  critical: "text-level-critical",
};

const openStorage = () => openSystemSettings("storage");

/**
 * "Ver o que ocupa o disco" and its failure line (§3.6). With rows in
 * SPEC-0020's category list it leads there instead of System Settings.
 */
function StorageSuggestion() {
  const t = useT();
  const { trigger, failed } = useOpenTarget(openStorage);
  const hasRows = usePanelStore((s) => (s.snapshot?.storage?.scan.result?.categories.length ?? 0) > 0);
  const focusStorage = usePanelStore((s) => s.focusStorage);
  return (
    <>
      <Button variant="primary" className="mt-2 self-start" onClick={hasRows ? focusStorage : trigger}>
        {t("verdict.action.storage")}
      </Button>
      {failed && (
        <p role="status" className="m-0 mt-1 text-secondary">
          {t("storage.openFailed")}
        </p>
      )}
    </>
  );
}

/**
 * The top of the panel (SPEC-0010 §3.6): level word as the `h1` with its
 * shape, one sentence about the main cause, how long, and at most one action.
 * Rendered in SPEC-0009's `verdict` slot only when the store is ready.
 */
export function VerdictCard() {
  const t = useT();
  const locale = useLocale();
  const health = usePanelStore((s) => s.snapshot?.health);
  const atUnix = usePanelStore((s) => s.snapshot?.atUnix);
  const apps = usePanelStore((s) => s.snapshot?.apps);
  const announcement = useVerdictAnnouncer();
  if (!health || atUnix === undefined) return null;

  const level = health.verdict;
  const seconds = elapsed(health.sinceUnix, atUnix);
  const suggestion = suggestionFor(health, apps);
  let action = null;
  switch (suggestion?.kind) {
    case "storage":
      action = <StorageSuggestion />;
      break;
    case "quit":
      action = <QuitSuggestion appKey={suggestion.key} />;
      break;
    case undefined:
      break;
  }

  return (
    <section
      className="verdict-card flex flex-col"
      data-level={level}
      aria-labelledby="verdict-word"
    >
      <div className="verdict-head flex items-center gap-2 text-verdict">
        <LevelShape level={level} />
        <h1 id="verdict-word" className={`m-0 text-verdict font-semibold leading-tight ${WORD_COLOUR[level]}`}>
          {t(`tray.level.${level}`)}
        </h1>
      </div>
      <p className="verdict-sentence m-0 mt-1 text-body wrap-anywhere">
        {verdictSentence(health, t, locale)}{" "}
        <span className="verdict-since text-secondary text-muted">
          <time dateTime={`PT${seconds}S`}>
            {t("verdict.since", { duration: formatDuration(seconds, t) })}
          </time>
        </span>
      </p>
      {action}
      <p role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        {announcement}
      </p>
    </section>
  );
}
