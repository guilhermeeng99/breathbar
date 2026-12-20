/**
 * Text size (FR-62, SPEC-0009 §3.6): root `rem` × 1.0 / 1.15 / 1.3. The root
 * rules live only in `styles/tokens.css`; this sets the attribute they key on.
 * SPEC-0013 persists the choice and calls `applyTextSize`.
 */
export type TextSize = "normal" | "large" | "xlarge";

export const TEXT_SIZES: readonly TextSize[] = ["normal", "large", "xlarge"];

export function isTextSize(value: unknown): value is TextSize {
  return typeof value === "string" && (TEXT_SIZES as readonly string[]).includes(value);
}

export function applyTextSize(size: TextSize, root: HTMLElement = document.documentElement) {
  root.dataset.textSize = size;
}
