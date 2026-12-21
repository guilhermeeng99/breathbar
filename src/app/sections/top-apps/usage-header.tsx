import { UsageFigure } from "@/components/ui/usage-figure";
import { formatMemory, formatPercent, spokenSize } from "@/lib/format";
import { useLocale, useT } from "@/lib/i18n-context";
import type { Dimension } from "@/lib/top-apps";
import { usePanelStore } from "@/stores/panel-store";

/**
 * The Memory or Processor card's "used / total" (SPEC-0025 §3.2): memory in
 * Activity Monitor's binary units, the processor as "23% / 100%", coloured by
 * the engine's held level. Nothing until the first snapshot.
 */
export function UsageHeader({ dim }: { dim: Dimension }) {
  const t = useT();
  const locale = useLocale();
  const usage = usePanelStore((s) => s.snapshot?.usage);
  if (!usage) return null;

  if (dim === "memory") {
    const used = formatMemory(usage.memoryUsedBytes, locale);
    const total = formatMemory(usage.memoryTotalBytes, locale);
    const label = t("apps.usage.memory", {
      used: spokenSize(used, t),
      total: spokenSize(total, t),
      level: t(`tray.level.${usage.memoryLevel}`),
    });
    return <UsageFigure used={used} total={total} level={usage.memoryLevel} label={label} />;
  }

  const pct = formatPercent(usage.cpuPct);
  const label = t("apps.usage.cpu", { pct, level: t(`tray.level.${usage.cpuLevel}`) });
  return <UsageFigure used={pct} total="100%" level={usage.cpuLevel} label={label} />;
}
