import { formatDisk, formatMemory, formatPercent } from "@/lib/format";
import type { Locale, Translate } from "@/lib/i18n";
import type { PanelSnapshot } from "@/lib/ipc";

/**
 * The menu bar icon's hover text for a demo snapshot, line by line as Rust
 * builds it (`tray/view.rs`, UX §2), from the app's own strings.
 */
export function tooltipLines(s: PanelSnapshot, locale: Locale, t: Translate): string[] {
  const { usage, storage, apps, health } = s;
  const heading = t("tray.tooltip.heading", { verdict: t(`tray.level.${health.verdict}`) });
  const top = apps.status === "ready" ? apps.rows.find((r) => r.key === apps.memoryOrder[0]) : undefined;
  let cause = t("tray.tooltip.okLine", { cpu: formatPercent(usage.cpuPct) });
  if (storage?.level === "critical") cause = t("tray.reason.diskFull");
  else if (usage.memoryLevel !== "ok") {
    cause = top
      ? t("tray.reason.memoryTopApp", { app: top.name, size: formatMemory(top.memoryBytes, locale) })
      : t("tray.reason.memory");
  }
  const lines = [heading, cause];
  if (storage) {
    const free = formatDisk(storage.available, locale);
    lines.push(
      storage.forecastDays === null
        ? t("tray.tooltip.disk", { free })
        : t("tray.tooltip.diskForecast", { free, days: storage.forecastDays }),
    );
  }
  return health.verdict === "ok" ? lines : [...lines, t("tray.tooltip.click")];
}
