import { useRef } from "react";
import { useLocale, useT } from "@/lib/i18n-context";
import type { ReasonDto, UsageDto } from "@/lib/ipc";
import { reasonSentence } from "@/lib/reasons";
import type { Dimension } from "@/lib/top-apps";
import { usePanelStore } from "@/stores/panel-store";

type Line = { reason: ReasonDto; easing: boolean };

function lineOf(usage: UsageDto | undefined, dim: Dimension): Line | null {
  if (!usage) return null;
  const [level, reason, easing] =
    dim === "memory"
      ? [usage.memoryLevel, usage.memoryReason, usage.memoryEasing]
      : [usage.cpuLevel, usage.cpuReason, usage.cpuEasing];
  return level !== "ok" && reason ? { reason, easing } : null;
}

/**
 * Why the card's figure is not green, in one line (SPEC-0029 §3.3); nothing
 * when it is. The line pushes the cards below it, so while the pointer or the
 * keyboard focus is in the panel it keeps what it had, and catches up afterwards.
 */
export function UsageReason({ dim }: { dim: Dimension }) {
  const t = useT();
  const locale = useLocale();
  const live = lineOf(
    usePanelStore((s) => s.snapshot?.usage),
    dim,
  );
  const frozen = usePanelStore((s) => s.pointerInside || s.focusInside);
  const shown = useRef(live);
  if (!frozen) shown.current = live;
  if (shown.current === null) return null;
  const { reason, easing } = shown.current;
  return (
    <p className="apps-reason text-secondary">
      {reasonSentence(reason, t, locale)}
      {easing && ` ${t("apps.usage.easing")}`}
    </p>
  );
}
