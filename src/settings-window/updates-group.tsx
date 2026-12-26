import { InstallError, RestartButton } from "@/app/footer-update";
import { Button } from "@/components/ui/button";
import type { Translate } from "@/lib/i18n";
import { useT } from "@/lib/i18n-context";
import { OS } from "@/lib/os";
import { checkForUpdates, type UpdateStatus, unavailableKey } from "@/lib/update";
import { selectUpdateStatus, useUpdateFeed, useUpdateStore } from "@/stores/update-store";
import { SwitchRow } from "./rows";

type Props = {
  autoCheck: boolean;
  /** A degraded view (the load failed): the switch cannot be changed. */
  disabled: boolean;
  /** The switch, through the window's serialised save queue. */
  onAutoCheck: (on: boolean) => void;
};

/**
 * The status line's text; `""` before the first answer and in a fresh `idle`.
 * Only the automatic check tries again later, so `autoCheck` picks the text.
 */
export function statusText(status: UpdateStatus | null, autoCheck: boolean, t: Translate): string {
  switch (status?.state) {
    case undefined:
      return "";
    case "unavailable":
      return t(unavailableKey(status.why));
    case "idle":
      if (status.last === "upToDate") return t("update.status.upToDate");
      if (status.last === "failed") return t(autoCheck ? "update.status.failed" : "update.status.failedManual");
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
 * The "Atualizações" page (SPEC-0022 §3.7, SPEC-0025 §3.3): the
 * automatic-check switch with its hint as the subtitle, then a row with the
 * status line and "Procurar agora" (and, in `ready`, the footer's restart
 * button), then the install error. Off macOS nothing updates itself, so only the
 * status line is there, which says so (SPEC-0035 §3.3).
 */
export function UpdatesGroup({ autoCheck, disabled, onAutoCheck }: Props) {
  const t = useT();
  useUpdateFeed();
  const status = useUpdateStore(selectUpdateStatus);
  const updates = OS === "macos";
  const showRestart = status?.state === "ready" || status?.state === "installing";
  return (
    <div className="settings-group updates" data-field="updates">
      <div className="bb-rows">
        {updates && (
          <SwitchRow
            name="autoCheckUpdates"
            label={t("update.auto.label")}
            sub={t("update.auto.hint")}
            checked={autoCheck}
            disabled={disabled}
            onChange={onAutoCheck}
          />
        )}
        <div className="bb-row">
          <p role="status" className="bb-row-sub updates-status">
            {statusText(status, autoCheck, t)}
          </p>
          {updates && (
            <div className="updates-actions">
              <Button onClick={checkNow} disabled={checkDisabled(status)}>
                {t("update.checkNow")}
              </Button>
              {showRestart && <RestartButton status={status} />}
            </div>
          )}
        </div>
      </div>
      {status !== null && <InstallError status={status} />}
    </div>
  );
}
