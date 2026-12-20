import { QuitActions, QuitStatus } from "@/app/sections/top-apps/quit-controls";
import { usePanelStore } from "@/stores/panel-store";

/**
 * The verdict card's "Sair do {app}" (SPEC-0014 §3.1 item 8): the same flow
 * as the row, opened and confirmed inside the card. Secondary variant,
 * provisionally (owner judgement, AC-19).
 */
export function QuitSuggestion({ appKey }: { appKey: string }) {
  const row = usePanelStore((s) =>
    s.snapshot?.apps.status === "ready" ? s.snapshot.apps.rows.find((r) => r.key === appKey) : undefined,
  );
  if (row === undefined) return null;
  return (
    <div className="verdict-quit mt-2 flex flex-col items-start">
      <QuitActions row={row} missing={false} origin="verdict" />
      <QuitStatus row={row} missing={false} origin="verdict" />
    </div>
  );
}
