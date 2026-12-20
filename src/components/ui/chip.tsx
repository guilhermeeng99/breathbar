import type { ReactNode } from "react";

export type ChipTone = "neutral" | "strained" | "critical";

type Props = { tone: ChipTone; children: ReactNode };

/**
 * A small filled pill with text, never colour alone (SPEC-0009 §3.10). The
 * tone set is fixed here; section specs add none.
 */
export function Chip({ tone, children }: Props) {
  return <span className={`bb-chip bb-chip--${tone}`}>{children}</span>;
}
