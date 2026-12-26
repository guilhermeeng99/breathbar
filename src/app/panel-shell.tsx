import {
  type FocusEvent,
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
} from "react";
import { useT } from "@/lib/i18n-context";
import { usePanelStore } from "@/stores/panel-store";
import { PanelFooter } from "./panel-footer";
import { VerdictCard } from "./sections/verdict/verdict-card";
import { TopAppsSection } from "./sections/top-apps/top-apps-section";
import { StorageSection } from "./sections/storage/storage-section";

/**
 * Slot order is fixed (UX §3); a section spec replaces its slot's child.
 * SPEC-0025: no "why" slot, and memory and processor are separate cards.
 */
export const SLOTS = ["verdict", "memory", "cpu", "storage"] as const;
export type SlotName = (typeof SLOTS)[number];
export type Sections = Partial<Record<SlotName, ReactNode>>;

type Props = {
  cardRef: RefObject<HTMLDivElement | null>;
  scrollRef: RefObject<HTMLElement | null>;
  contentRef: RefObject<HTMLDivElement | null>;
  /** This desktop shows no icon: the first line says so (SPEC-0033 §3.6). */
  noTray?: boolean;
  sections?: Sections;
};

/**
 * The layout shell (SPEC-0009 §3.5): a scrolling body with fixed slots and a
 * footer outside it. `panel-view` is keyed by `viewEpoch`, so every section's
 * local state resets on hide; `panel-content` stays the observed node.
 */
export function PanelShell({ cardRef, scrollRef, contentRef, noTray = false, sections = {} }: Props) {
  const t = useT();
  const status = usePanelStore((s) => s.status);
  const snapshot = usePanelStore((s) => s.snapshot);
  const viewEpoch = usePanelStore((s) => s.viewEpoch);
  const setInside = usePanelStore((s) => s.setInside);

  // SPEC-0029 §3.3. "Move" too: after a hide the card is the same node, so a
  // pointer that is already over it causes no new "enter".
  const onPointer = () => setInside({ pointerInside: true });
  // Focus counts for the keyboard and VoiceOver, not after a click: the pointer
  // speaks for the mouse, and a clicked button can keep the focus for good.
  const clicked = useRef(false);
  // The scroll area holds the focus while nobody uses the keyboard (§3.7).
  const focusOn = useCallback(
    (target: EventTarget | null) => setInside({ focusInside: !clicked.current && target !== scrollRef.current }),
    [scrollRef, setInside],
  );
  const onPointerDown = () => {
    clicked.current = true;
    setInside({ pointerInside: true, focusInside: false });
  };
  const onBlur = (event: FocusEvent) => {
    if (!event.currentTarget.contains(event.relatedTarget)) setInside({ focusInside: false });
  };

  // Any key, not only one inside the card: after a click in the footer WebKit
  // focuses `.panel-root`, and the next Tab starts from there.
  useEffect(() => {
    const onKey = ({ target }: KeyboardEvent) => {
      clicked.current = false;
      if (cardRef.current?.contains(target as Node)) focusOn(target);
    };
    document.addEventListener("keydown", onKey, true);
    return () => document.removeEventListener("keydown", onKey, true);
  }, [cardRef, focusOn]);

  // Home view: the body is at the top before the window is ordered front.
  useLayoutEffect(() => {
    if (scrollRef.current) scrollRef.current.scrollTop = 0;
    clicked.current = false;
  }, [viewEpoch, scrollRef]);

  // Focus rescue: an update that removed the focused element leaves focus on body.
  useEffect(() => {
    const active = document.activeElement;
    if (active === null || active === document.body) {
      scrollRef.current?.focus({ preventScroll: true });
    }
  }, [snapshot, scrollRef]);

  const content: Record<SlotName, ReactNode> = {
    verdict: <VerdictCard />,
    memory: <TopAppsSection dim="memory" />,
    cpu: <TopAppsSection dim="cpu" />,
    storage: <StorageSection />,
    ...sections,
  };

  return (
    <div
      ref={cardRef}
      className="panel-card"
      onPointerOver={onPointer}
      onPointerMove={onPointer}
      onPointerLeave={() => setInside({ pointerInside: false })}
      onPointerDownCapture={onPointerDown}
      onFocus={(event) => focusOn(event.target)}
      onBlur={onBlur}
    >
      <main ref={scrollRef} tabIndex={-1} className="panel-scroll">
        <div ref={contentRef} className="panel-content">
          <div key={viewEpoch} className="panel-view">
            {noTray && <p className="panel-status text-secondary text-muted">{t("panel.noTray")}</p>}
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
