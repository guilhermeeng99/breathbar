import { useId } from "react";
import { Button } from "@/components/ui/button";
import { useLoginItem } from "@/hooks/use-login-item";
import { useT } from "@/lib/i18n-context";
import { OS } from "@/lib/os";
import { SwitchRow } from "@/settings-window/rows";

/**
 * "Abrir ao iniciar sessão" (FR-60, SPEC-0016 §3.10), in the Settings
 * window: a switch row (SPEC-0025 §3.3; put it in a `bb-rows`
 * card) whose subtitle is the hint. Checked only when macOS says the item is
 * enabled; when macOS wants the user's approval, a note and a button to Login
 * Items under the hint. Linux has no such page, so no button (SPEC-0035 §3.2).
 */
export function LoginItemSwitch() {
  const t = useT();
  const { state, busy, error, failures, toggle, openSettings } = useLoginItem();
  const id = useId();
  const hintId = `${id}-hint`;
  const noteId = `${id}-note`;
  const approval = state === "needsApproval";
  const unavailable = state === "unavailable";

  return (
    <SwitchRow
      label={t("loginItem.label")}
      sub={t(unavailable ? "loginItem.unavailable" : "loginItem.hint")}
      subId={hintId}
      describedBy={approval ? `${hintId} ${noteId}` : hintId}
      checked={state === "on"}
      disabled={busy || unavailable}
      busy={busy}
      onChange={toggle}
    >
      {approval && (
        <p id={noteId} className="bb-row-sub login-item-note">
          {t("loginItem.needsApproval")}
        </p>
      )}
      {error && (
        // `key`: each failure remounts the line, so VoiceOver announces it again.
        <p key={failures} role="alert" className="settings-alert login-item-note">
          {t("loginItem.error")}
        </p>
      )}
      {(approval || error) && OS !== "linux" && (
        <Button className="login-item-button" onClick={openSettings}>
          {t("loginItem.openSettings")}
        </Button>
      )}
    </SwitchRow>
  );
}
