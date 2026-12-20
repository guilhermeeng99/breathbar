import type { CSSProperties } from "react";
import type { Level } from "@/lib/ipc";

type Props = {
  value: number;
  max: number;
  /** What is measured ("Memory"). */
  label: string;
  /** Spoken value with units written out ("6,1 gigabytes, 38% da memória"). */
  valueText: string;
  /** A level colour for the fill; neutral by default. */
  tone?: Level;
};

/**
 * A single-value meter (SPEC-0009 §3.10). The fill width goes through
 * `--bb-fill` in the `style` prop (CSSOM, allowed by the CSP).
 */
export function Meter({ value, max, label, valueText, tone }: Props) {
  const safeMax = max > 0 ? max : 1;
  const clamped = Math.min(Math.max(value, 0), safeMax);
  const pct = (clamped / safeMax) * 100;
  const style = { "--bb-fill": `${pct}%` } as CSSProperties;
  const classes = ["bb-meter", tone ? `bb-meter--${tone}` : ""].filter(Boolean);
  return (
    <div
      role="meter"
      aria-valuemin={0}
      aria-valuemax={safeMax}
      aria-valuenow={clamped}
      aria-label={label}
      aria-valuetext={valueText}
      className={classes.join(" ")}
      style={style}
    >
      <div className="bb-meter-fill" />
    </div>
  );
}
