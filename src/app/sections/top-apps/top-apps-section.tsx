import { type FocusEvent, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { Section } from "@/components/ui/section";
import { useListNavigation } from "@/hooks/use-list-navigation";
import { useLocale, useT } from "@/lib/i18n-context";
import type { AppRowDto } from "@/lib/ipc";
import {
  barMax,
  type Dimension,
  defaultDimension,
  iconKeys,
  others,
  othersCountText,
  othersText,
  systemText,
  topRows,
  visibleRows,
} from "@/lib/top-apps";
import { useAppIconsStore } from "@/stores/app-icons-store";
import { usePanelStore } from "@/stores/panel-store";
import { AggregateRow, AppRow, isExpandable } from "./app-row";
import { DimensionSwitch } from "./dimension-switch";

/** Rule 8: the rows and automatic dimension captured when the freeze began. */
type Freeze = { rows: AppRowDto[]; auto: Dimension };

/**
 * "Quem mais usa" (FR-14, FR-15, SPEC-0011). Local state (pick, expansion,
 * freeze) resets with SPEC-0009's home-view remount.
 */
export function TopAppsSection() {
  const t = useT();
  const locale = useLocale();
  const uid = useId();
  const apps = usePanelStore((s) => s.snapshot?.apps);
  const health = usePanelStore((s) => s.snapshot?.health);
  const icons = useAppIconsStore((s) => s.icons);
  const requestIcons = useAppIconsStore((s) => s.requestIcons);
  const onListKeyDown = useListNavigation();

  const [pick, setPick] = useState<Dimension | null>(null);
  const [freeze, setFreeze] = useState<Freeze | null>(null);
  const [hover, setHover] = useState(false);
  const [focusInside, setFocusInside] = useState(false);
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [activeKey, setActiveKey] = useState<string | null>(null);
  const sectionRef = useRef<HTMLDivElement>(null);
  const lastFocus = useRef<{ key: string; index: number } | null>(null);
  /** Key of a row button removed while it held focus, set in this commit. */
  const droppedFocus = useRef<string | null>(null);

  const ready = apps?.status === "ready" ? apps : null;
  const auto = freeze?.auto ?? (health ? defaultDimension(health) : "memory");
  const dim = pick ?? auto;
  const rows = ready ? visibleRows(ready, dim, freeze?.rows ?? null) : [];
  const latest = useRef({ rows, auto });
  latest.current = { rows, auto };

  // Freeze while the pointer or focus is inside; catch up when both leave.
  const frozen = hover || focusInside;
  useEffect(() => {
    setFreeze((f) => (frozen ? (f ?? { ...latest.current }) : null));
  }, [frozen]);

  // Rule 8: a frozen row keeps its *last* data, so fold each snapshot's fresh
  // DTOs back into the freeze; a row that later leaves keeps those values.
  useEffect(() => {
    setFreeze((f) => {
      if (f === null || rows.length !== f.rows.length || rows.every((r, i) => r === f.rows[i])) return f;
      return { ...f, rows };
    });
  });

  useEffect(() => {
    if (ready) requestIcons(iconKeys(ready));
  }, [ready, requestIcons]);

  // After the freeze, a focused row that dropped out hands focus to the next
  // row button (or the switch), before SPEC-0009's rescue to panel-scroll.
  useLayoutEffect(() => {
    const dropped = droppedFocus.current;
    droppedFocus.current = null;
    const last = lastFocus.current;
    const root = sectionRef.current;
    // Only when the focused row's own button was just removed, not when focus
    // had already left and a stale row drops out later.
    if (!last || !root || dropped !== last.key || rows.some((r) => r.key === last.key)) return;
    const active = document.activeElement;
    if (active !== null && active !== document.body) return;
    const buttons = [...root.querySelectorAll<HTMLElement>("[data-nav-item]")];
    const target =
      buttons[Math.min(last.index, buttons.length - 1)] ??
      root.querySelector<HTMLElement>("[data-apps-switch]:checked");
    lastFocus.current = null;
    target?.focus();
  });

  const choose = (next: Dimension) => {
    setPick(next);
    setFreeze((f) => (f && ready ? { rows: topRows(ready, next), auto: f.auto } : f));
  };

  const toggle = (key: string, open: boolean) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (open) next.add(key);
      else next.delete(key);
      return next;
    });

  const onFocusRow = (key: string) => {
    setActiveKey(key);
    const buttons = [...(sectionRef.current?.querySelectorAll("[data-nav-item]") ?? [])];
    const index = buttons.findIndex((b) => b.closest("[data-key]")?.getAttribute("data-key") === key);
    lastFocus.current = { key, index: Math.max(0, index) };
  };

  const onFocusedUnmount = (key: string) => {
    droppedFocus.current = key;
  };

  const onBlur = (event: FocusEvent<HTMLDivElement>) => {
    const next = event.relatedTarget;
    if (!(next instanceof Node) || !event.currentTarget.contains(next)) setFocusInside(false);
    if (next instanceof Node && !event.currentTarget.contains(next)) lastFocus.current = null;
  };

  const buttonKeys = rows.filter(isExpandable).map((r) => r.key);
  const present = new Set(ready?.rows.map((r) => r.key));
  const stop = activeKey !== null && buttonKeys.includes(activeKey) ? activeKey : buttonKeys[0];
  const max = barMax(rows, dim);
  const rest = ready ? others(ready, dim, rows) : null;
  const system = ready ? systemText(ready, dim, locale, t) : null;
  const titleId = `${uid}-title`;

  return (
    <div
      ref={sectionRef}
      className="apps-section"
      onPointerEnter={() => setHover(true)}
      onPointerLeave={() => setHover(false)}
      onFocus={() => setFocusInside(true)}
      onBlur={onBlur}
    >
      <Section id={titleId} title={t("apps.title")} actions={<DimensionSwitch value={dim} onChange={choose} />}>
        {apps?.status === "pending" && <p className="apps-status text-secondary">{t("apps.pending")}</p>}
        {apps?.status === "unavailable" && (
          <p className="apps-status text-secondary">{t("apps.unavailable")}</p>
        )}
        {ready && (
          <ul className="apps-list" aria-labelledby={titleId} data-nav-list onKeyDown={onListKeyDown}>
            {rows.map((row, i) => (
              <AppRow
                key={row.key}
                row={row}
                dim={dim}
                max={max}
                ramBytes={ready.ramBytes}
                icon={row.hasIcon ? icons[row.key] : null}
                expanded={expanded.has(row.key)}
                onToggle={toggle}
                onFocusRow={onFocusRow}
                onFocusedUnmount={onFocusedUnmount}
                tabIndex={row.key === stop ? 0 : -1}
                idBase={`${uid}-r${i}`}
                missing={!present.has(row.key)}
              />
            ))}
            {rest && (
              <AggregateRow
                kind="others"
                label={t("apps.others")}
                value={othersText(rest.value, dim, locale)}
                note={othersCountText(rest.count, t)}
                idBase={`${uid}-others`}
              />
            )}
            {system !== null && (
              <AggregateRow
                kind="system"
                label={t("app.system")}
                value={system}
                note={t("apps.systemNote")}
                idBase={`${uid}-system`}
              />
            )}
          </ul>
        )}
      </Section>
    </div>
  );
}
