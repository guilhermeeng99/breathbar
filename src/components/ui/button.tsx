import type { ButtonHTMLAttributes } from "react";

export type ButtonVariant = "primary" | "secondary" | "link";

type Props = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "type"> & {
  variant?: ButtonVariant;
};

/**
 * Every action is a `<button type="button">` (UX §8): min height
 * `--bb-hit`, a visible focus ring (SPEC-0009 §3.10).
 */
export function Button({ variant = "secondary", className, ...rest }: Props) {
  const classes = ["bb-button", "bb-hit", `bb-button--${variant}`, className].filter(Boolean);
  return <button type="button" className={classes.join(" ")} {...rest} />;
}
