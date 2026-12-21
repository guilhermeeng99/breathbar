import { Button } from "@/components/ui/button";
import { useT } from "@/lib/i18n-context";
import { applyUpdate, type UpdateStatus } from "@/lib/update";
import { selectUpdateStatus, useUpdateStore } from "@/stores/update-store";

function apply() {
  // `notReady` only if the status changed under the click; the event fixes the UI.
  applyUpdate().catch((error: unknown) => console.error("apply_update failed", error));
}

/**
 * "Reiniciar para atualizar" (SPEC-0022 §3.7), shared by the panel footer
 * and the Settings group. In `installing` it is disabled and busy; no live
 * region, so nothing is announced while the panel updates.
 */
export function RestartButton({ status }: { status: UpdateStatus }) {
  const t = useT();
  const installing = status.state === "installing";
  return (
    <Button
      variant="primary"
      onClick={apply}
      disabled={installing}
      aria-busy={installing ? true : undefined}
    >
      {installing ? t("update.installing") : t("update.restart")}
    </Button>
  );
}

/** The install error line, shown in `ready` after a failed install. */
export function InstallError({ status }: { status: UpdateStatus }) {
  const t = useT();
  if (status.state !== "ready" || !status.installError) return null;
  return (
    <p role="alert" className="footer-update-error">
      {t("update.error.install")}
    </p>
  );
}

/**
 * The panel footer's update slot (SPEC-0022 §3.7, amends SPEC-0009 §3.8): a
 * row above the links, rendered only in `ready` and `installing`, before the
 * links in Tab order. Compact since SPEC-0025: muted text and the button.
 *
 *   Versão 1.0.1 pronta.                 [Reiniciar para atualizar]
 */
export function FooterUpdate() {
  const t = useT();
  const status = useUpdateStore(selectUpdateStatus);
  if (status?.state !== "ready" && status?.state !== "installing") return null;
  return (
    <div className="footer-update" data-footer-slot="update">
      <div className="footer-update-row">
        <p className="footer-update-text">{t("update.ready", { version: status.version })}</p>
        <RestartButton status={status} />
      </div>
      <InstallError status={status} />
    </div>
  );
}
