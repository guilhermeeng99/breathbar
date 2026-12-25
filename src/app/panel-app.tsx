import { useRef } from "react";
import { usePanel } from "@/hooks/use-panel";
import { usePanelFeed } from "@/hooks/use-panel-feed";
import { PanelShell, type Sections } from "./panel-shell";

type Props = {
  /** Tests replace slot content; the app passes nothing. */
  sections?: Sections;
};

/**
 * The menu bar panel (SPEC-0002 §3.8, SPEC-0009 §3.5). The window is
 * transparent: the card, its arrow and its shadow are drawn here, inside the
 * margins Rust leaves. The locale comes from `LocaleProvider`.
 */
export function PanelApp({ sections }: Props) {
  const cardRef = useRef<HTMLDivElement>(null);
  const scrollRef = useRef<HTMLElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const { arrowX, noTray } = usePanel({ card: cardRef, scroll: scrollRef, content: contentRef });
  usePanelFeed();

  return (
    <div tabIndex={-1} className="panel-root">
      <div className="panel-arrow-track" aria-hidden="true">
        {arrowX !== null && (
          <div
            className="panel-arrow"
            data-testid="panel-arrow"
            style={{ left: `${arrowX}px`, transform: "translateX(-50%)" }}
          />
        )}
      </div>
      <PanelShell
        cardRef={cardRef}
        scrollRef={scrollRef}
        contentRef={contentRef}
        noTray={noTray}
        sections={sections}
      />
    </div>
  );
}
