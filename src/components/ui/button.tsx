import type { ComponentPropsWithRef } from "react";

export type ButtonVariant = "primary" | "secondary" | "link" | "danger";

type Props = Omit<ComponentPropsWithRef<"button">, "type"> & {
  variant?: ButtonVariant;
};

/**
 * Every action is a `<button type="button">` (UX §8): min height
 * `--bb-hit`, a visible focus ring (SPEC-0009 §3.10). `danger` is only for
 * "Forçar saída" (SPEC-0014 §3.7).
 */
export function Button({ variant = "secondary", className, ...rest }: Props) {
  const classes = ["bb-button", "bb-hit", `bb-button--${variant}`, className].filter(Boolean);
  return <button type="button" className={classes.join(" ")} {...rest} />;
}
