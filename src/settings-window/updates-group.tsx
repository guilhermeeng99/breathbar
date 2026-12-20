import { InstallError, RestartButton } from "@/app/footer-update";
import { Button } from "@/components/ui/button";
import type { Translate } from "@/lib/i18n";
import { useT } from "@/lib/i18n-context";
import { checkForUpdates, type UpdateStatus, unavailableKey } from "@/lib/update";
import { selectUpdateStatus, useUpdateFeed, useUpdateStore } from "@/stores/update-store";

const HINT_ID = "settings-updates-hint";

type Props = {
  autoCheck: boolean;
  /** A degraded view (the load failed): the switch cannot be changed. */
  disabled: boolean;
  /** The switch, through the window's serialised save queue. */
  onAutoCheck: (on: boolean) => void;
};

/** The status line's text; `""` before the first answer and in a fresh `idle`. */
export function statusText(status: UpdateStatus | null, t: Translate): string {
  switch (status?.state) {
    case undefined:
      return "";
    case "unavailable":
      return t(unavailableKey(status.why));
    case "idle":
      if (status.last === "upToDate") return t("update.status.upToDate");
      if (status.last === "failed") return t("update.status.failed");
      return "";
    case "checking":
      return t("update.status.checking");
    case "downloading":
      return t("update.status.downloading", { version: status.version });
    case "ready":
      return t("update.ready", { version: status.version });
    case "installing":
      return t("update.installing");
  }
}

/** "Procurar agora" waits while busy, and has nothing to do when unavailable. */
function checkDisabled(status: UpdateStatus | null): boolean {
  return status === null || ["checking", "downloading", "installing", "unavailable"].includes(status.state);
}

function checkNow() {
  checkForUpdates().catch((error: unknown) => console.error("check_for_updates failed", error));
}

/**
 * "Atualizações" (SPEC-0022 §3.7): the automatic-check switch and its hint,
 * "Procurar agora", a status line, and in `ready` the footer's restart button.
 */
export function UpdatesGroup({ autoCheck, disabled, onAutoCheck }: Props) {
  const t = useT();
  useUpdateFeed();
  const status = useUpdateStore(selectUpdateStatus);
  const showRestart = status?.state === "ready" || status?.state === "installing";
  return (
    <fieldset className="settings-group updates" data-field="updates">
      <legend className="settings-legend">{t("update.legend")}</legend>
      <label className="settings-option bb-hit">
        <input
          type="checkbox"
          name="autoCheckUpdates"
          checked={autoCheck}
          disabled={disabled}
          aria-describedby={HINT_ID}
          onChange={(event) => onAutoCheck(event.currentTarget.checked)}
        />
        <span>{t("update.auto.label")}</span>
      </label>
      <p id={HINT_ID} className="settings-note">
        {t("update.auto.hint")}
      </p>
      <div className="updates-actions">
        <Button onClick={checkNow} disabled={checkDisabled(status)}>
          {t("update.checkNow")}
        </Button>
        {showRestart && <RestartButton status={status} />}
      </div>
      <p role="status" className="settings-note updates-status">
        {statusText(status, t)}
      </p>
      {status !== null && <InstallError status={status} />}
    </fieldset>
  );
}
