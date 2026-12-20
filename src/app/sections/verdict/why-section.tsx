import { Chip } from "@/components/ui/chip";
import { Section } from "@/components/ui/section";
import { useLocale, useT } from "@/lib/i18n-context";
import { reasonText } from "@/lib/reasons";
import { usePanelStore } from "@/stores/panel-store";
import { LevelShape } from "./level-shape";

/**
 * "Por que está assim" (SPEC-0010 §3.7): the engine's reasons in DTO order
 * (never re-sorted), each with a severity shape, a spoken severity prefix and
 * the "temporário" chip. Ok → "Nada pesando agora".
 */
export function WhySection() {
  const t = useT();
  const locale = useLocale();
  const health = usePanelStore((s) => s.snapshot?.health);
  const atUnix = usePanelStore((s) => s.snapshot?.atUnix);
  if (!health || atUnix === undefined) return null;

  const items = health.reasons.slice(0, 3).flatMap((reason, index) => {
    const text = reasonText(reason, t, locale, atUnix);
    return text === null ? [] : [{ reason, text, index }];
  });

  return (
    <Section id="why-title" title={t("why.title")}>
      {items.length === 0 ? (
        <p className="m-0 text-body">{t("why.nothing")}</p>
      ) : (
        <ul className="why-list m-0 flex list-none flex-col gap-1.5 p-0">
          {items.map(({ reason, text, index }) => (
            <li
              key={`${index}-${reason.kind}`}
              data-severity={reason.severity}
              className="flex items-baseline gap-2 text-body"
            >
              <LevelShape severity={reason.severity} size="bullet" />
              <span className="min-w-0 wrap-anywhere">
                <span className="sr-only">{t(`why.severity.${reason.severity}`)} </span>
                <span>{text}</span>
                {reason.temporary && (
                  <>
                    {" "}
                    <Chip tone="neutral">{t("why.temporary")}</Chip>
                  </>
                )}
              </span>
            </li>
          ))}
        </ul>
      )}
    </Section>
  );
}
