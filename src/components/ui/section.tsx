import type { ReactNode } from "react";

type Props = {
  /** Id of the heading; the section is labelled by it. */
  id: string;
  title: string;
  /** Header actions, on the right of the title. */
  actions?: ReactNode;
  children?: ReactNode;
};

/** A panel section announced by its heading (UX §8, SPEC-0009 §3.10). */
export function Section({ id, title, actions, children }: Props) {
  return (
    <section aria-labelledby={id}>
      <div className="bb-section-header">
        <h2 id={id} className="bb-section-title text-title">
          {title}
        </h2>
        {actions}
      </div>
      {children}
    </section>
  );
}
