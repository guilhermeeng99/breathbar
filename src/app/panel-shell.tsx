import { type ReactNode, type RefObject, useEffect, useLayoutEffect } from "react";
import { useT } from "@/lib/i18n-context";
import { usePanelStore } from "@/stores/panel-store";
import { PanelFooter } from "./panel-footer";

/** Slot order is fixed (UX §3); a section spec replaces its slot's child. */
export const SLOTS = ["verdict", "why", "apps", "storage"] as const;
export type SlotName = (typeof SLOTS)[number];
export type Sections = Partial<Record<SlotName, ReactNode>>;

type Props = {
  cardRef: RefObject<HTMLDivElement | null>;
  scrollRef: RefObject<HTMLElement | null>;
  contentRef: RefObject<HTMLDivElement | null>;
  sections?: Sections;
};

/** Interim verdict heading until SPEC-0010: the level word as the `h1`. */
function InterimVerdict() {
  const t = useT();
  const verdict = usePanelStore((s) => s.snapshot?.health.verdict);
  if (!verdict) return null;
  return <h1 className="panel-verdict text-verdict">{t(`tray.level.${verdict}`)}</h1>;
}

/**
 * The layout shell (SPEC-0009 §3.5): a scrolling body with fixed slots and a
 * footer outside it. `panel-view` is keyed by `viewEpoch`, so every section's
 * local state resets on hide; `panel-content` stays the observed node.
 */
export function PanelShell({ cardRef, scrollRef, contentRef, sections = {} }: Props) {
  const t = useT();
  const status = usePanelStore((s) => s.status);
  const snapshot = usePanelStore((s) => s.snapshot);
  const viewEpoch = usePanelStore((s) => s.viewEpoch);

  // Home view: the body is at the top before the window is ordered front.
  useLayoutEffect(() => {
    if (scrollRef.current) scrollRef.current.scrollTop = 0;
  }, [viewEpoch, scrollRef]);

  // Focus rescue: an update that removed the focused element leaves focus on body.
  useEffect(() => {
    const active = document.activeElement;
    if (active === null || active === document.body) {
      scrollRef.current?.focus({ preventScroll: true });
    }
  }, [snapshot, scrollRef]);

  const content: Record<SlotName, ReactNode> = {
    verdict: <InterimVerdict />,
    why: null,
    apps: null,
    storage: null,
    ...sections,
  };

  return (
    <div ref={cardRef} className="panel-card">
      <main ref={scrollRef} tabIndex={-1} className="panel-scroll">
        <div ref={contentRef} className="panel-content">
          <div key={viewEpoch} className="panel-view">
            {status === "ready" ? (
              SLOTS.map((name) => (
                <div key={name} data-section={name}>
                  {content[name]}
                </div>
              ))
            ) : (
              <p className="panel-status text-secondary text-muted">
                {t(status === "error" ? "panel.error" : "panel.loading")}
              </p>
            )}
          </div>
        </div>
      </main>
      <PanelFooter />
    </div>
  );
}
