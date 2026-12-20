import { useLocale, useT } from "@/lib/i18n-context";
import type { AppRowDto } from "@/lib/ipc";
import { type Dimension, moreText, processList, valueOf, valueText } from "@/lib/top-apps";

type Props = {
  id: string;
  row: AppRowDto;
  dim: Dimension;
  hidden: boolean;
};

/** An expanded app's processes (FR-15, SPEC-0011 §3.1 rule 9). */
export function ProcessList({ id, row, dim, hidden }: Props) {
  const t = useT();
  const locale = useLocale();
  const { rows, more } = processList(row, dim);
  return (
    <ul
      id={id}
      hidden={hidden}
      className="apps-processes"
      aria-label={t("apps.processes.label", { app: row.name })}
    >
      {rows.map((p) => (
        <li key={p.pid} className="apps-process text-secondary">
          <span className="apps-process-name" title={p.name} data-user-data>
            {p.name}
          </span>
          <span className="apps-value tabular">{valueText(valueOf(p, dim), dim, locale, t)}</span>
        </li>
      ))}
      {more > 0 && <li className="apps-process apps-more text-secondary">{moreText(more, t)}</li>}
    </ul>
  );
}
