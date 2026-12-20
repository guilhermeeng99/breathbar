import type { Level, Severity } from "@/lib/ipc";

type Props = ({ level: Level; severity?: never } | { severity: Severity; level?: never }) & {
  /** `card`: 1em of the verdict word; `bullet`: 0.75em of the reason text. */
  size?: "card" | "bullet";
};

export type ShapeName = "check" | "half" | "alert" | "outline";

const SHAPE: Record<Level | Severity, ShapeName> = {
  ok: "check",
  strained: "half",
  critical: "alert",
  info: "outline",
};

const COLOUR: Record<ShapeName, string> = {
  check: "text-level-ok",
  half: "text-level-strained",
  alert: "text-level-critical",
  outline: "text-muted",
};

/** A filled circle with an exclamation mark cut out (even-odd). */
const ALERT_PATH =
  "M8 1a7 7 0 1 1 0 14A7 7 0 0 1 8 1Z M7 3.5h2v6H7Z M8 10.9a1.1 1.1 0 1 1 0 2.2a1.1 1.1 0 1 1 0-2.2Z";

function Marks({ shape }: { shape: ShapeName }) {
  switch (shape) {
    case "check":
      return (
        <>
          <circle cx="8" cy="8" r="6.75" fill="none" stroke="currentColor" strokeWidth="1.5" />
          <path
            d="M5 8.25l2 2 4-4.5"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      );
    case "half":
      return (
        <>
          <circle cx="8" cy="8" r="6.75" fill="none" stroke="currentColor" strokeWidth="1.5" />
          <path d="M8 1.25A6.75 6.75 0 0 0 8 14.75Z" fill="currentColor" />
        </>
      );
    case "alert":
      return <path d={ALERT_PATH} fill="currentColor" fillRule="evenodd" />;
    case "outline":
      return <circle cx="8" cy="8" r="4.25" fill="none" stroke="currentColor" strokeWidth="1.5" />;
  }
}

/**
 * The level and severity shapes (SPEC-0010 §3.7, NFR-5: never colour alone),
 * mirroring the tray glyph marks. Decorative: the text says the level.
 */
export function LevelShape({ level, severity, size = "card" }: Props) {
  const shape = SHAPE[level ?? severity];
  const box = size === "card" ? "size-[1em]" : "size-[0.75em]";
  return (
    <svg
      viewBox="0 0 16 16"
      aria-hidden="true"
      focusable="false"
      data-shape={shape}
      className={`shrink-0 ${box} ${COLOUR[shape]}`}
    >
      <Marks shape={shape} />
    </svg>
  );
}
