import type { Level } from "@/lib/ipc";

type Props = {
  /** Formatted used amount, e.g. "8,8 GB" or "23%". */
  used: string;
  /** Formatted total, e.g. "16,0 GB" or "100%". */
  total: string;
  /** Colours the used amount (storage maps "low" to "strained"). */
  level: Level;
  /** The full sentence VoiceOver reads: units spoken, level in words (UX §8). */
  label: string;
};

const LEVEL_CLASS: Readonly<Record<Level, string>> = {
  ok: "text-level-ok",
  strained: "text-level-strained",
  critical: "text-level-critical",
};

/**
 * "used / total" in a card header's top-right corner, like Pacebar
 * (SPEC-0025 §3.2): the used amount large, bold and coloured by level, then a
 * muted " / total". The level is never colour alone: the visible figure is
 * hidden from assistive tech and `label`, which names the level, is read
 * instead. Pass it as `Section`'s `actions`.
 */
export function UsageFigure({ used, total, level, label }: Props) {
  return (
    <p className="bb-usage" data-level={level}>
      <span aria-hidden="true">
        <span className={`bb-usage-used ${LEVEL_CLASS[level]}`}>{used}</span>
        <span className="bb-usage-total"> / {total}</span>
      </span>
      <span className="sr-only">{label}</span>
    </p>
  );
}
