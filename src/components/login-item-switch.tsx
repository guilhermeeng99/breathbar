import { useId } from "react";
import { Button } from "@/components/ui/button";
import { useLoginItem } from "@/hooks/use-login-item";
import { useT } from "@/lib/i18n-context";

/**
 * "Abrir ao iniciar sessão" (FR-60, SPEC-0016 §3.10), shared by the Settings
 * and onboarding windows. Checked only when macOS says the item is enabled;
 * when macOS wants the user's approval, a note and a button to Login Items.
 */
export function LoginItemSwitch() {
  const t = useT();
  const { state, busy, error, failures, toggle, openSettings } = useLoginItem();
  const id = useId();
  const hintId = `${id}-hint`;
  const noteId = `${id}-note`;
  const approval = state === "needsApproval";
  const unavailable = state === "unavailable";
  const describedBy = approval ? `${hintId} ${noteId}` : hintId;

  return (
    <div className="login-item">
      <label className="settings-option bb-hit">
        <input
          type="checkbox"
          role="switch"
          checked={state === "on"}
          disabled={busy || unavailable}
          aria-busy={busy}
          aria-describedby={describedBy}
          onChange={toggle}
        />
        <span>{t("loginItem.label")}</span>
      </label>
      <p id={hintId} className="settings-note">
        {t(unavailable ? "loginItem.unavailable" : "loginItem.hint")}
      </p>
      {approval && (
        <p id={noteId} className="settings-note login-item-note">
          {t("loginItem.needsApproval")}
        </p>
      )}
      {error && (
        // `key`: each failure remounts the line, so VoiceOver announces it again.
        <p key={failures} role="alert" className="settings-alert login-item-note">
          {t("loginItem.error")}
        </p>
      )}
      {(approval || error) && (
        <Button className="login-item-button" onClick={openSettings}>
          {t("loginItem.openSettings")}
        </Button>
      )}
    </div>
  );
}
