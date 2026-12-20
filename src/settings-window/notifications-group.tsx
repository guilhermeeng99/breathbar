import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useT } from "@/lib/i18n-context";
import { type MutedApp, setAppMuted } from "@/lib/settings";
import { useSettingsStore } from "@/stores/settings-store";

const HINT_ID = "settings-notifications-hint";
const MUTED_ID = "settings-notifications-muted";

type Props = {
  enabled: boolean;
  muted: readonly MutedApp[];
  /** A degraded view (the load failed): nothing can be changed. */
  disabled: boolean;
  /** The on/off switch, through the window's serialised save queue. */
  onEnabled: (enabled: boolean) => void;
};

/**
 * "Notificações" (SPEC-0015 §3.8, UX §4): the on/off switch and the muted
 * apps, each with "Voltar a avisar" (`set_app_muted`, `muted: false`). The
 * list stays usable when notifications are off.
 */
export function NotificationsGroup({ enabled, muted, disabled, onEnabled }: Props) {
  const t = useT();
  /** Keys with an unmute in flight (one call per row). */
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  /** Failures since the last success; also the alert's `key` (re-announced). */
  const [failures, setFailures] = useState(0);

  const unmute = (key: string) => {
    if (busy.has(key)) return;
    setBusy((b) => new Set(b).add(key));
    setAppMuted(key, false)
      .then(
        (view) => {
          useSettingsStore.getState().receive(view);
          setFailures(0);
        },
        (error: unknown) => {
          console.error("set_app_muted failed", error);
          setFailures((n) => n + 1);
        },
      )
      .finally(() =>
        setBusy((b) => {
          const next = new Set(b);
          next.delete(key);
          return next;
        }),
      );
  };

  return (
    <fieldset className="settings-group" data-field="notifications">
      <legend className="settings-legend">{t("settings.notifications.legend")}</legend>
      <label className="settings-option bb-hit">
        <input
          type="checkbox"
          checked={enabled}
          disabled={disabled}
          aria-describedby={HINT_ID}
          onChange={(event) => onEnabled(event.currentTarget.checked)}
        />
        <span>{t("settings.notifications.enabled")}</span>
      </label>
      <p id={HINT_ID} className="settings-note">
        {t("settings.notifications.hint")}
      </p>
      <p id={MUTED_ID} className="settings-sublegend settings-muted-title">
        {t("settings.notifications.muted")}
      </p>
      {muted.length === 0 ? (
        <p className="settings-note settings-muted-empty">{t("settings.notifications.mutedEmpty")}</p>
      ) : (
        <ul className="settings-muted" aria-labelledby={MUTED_ID}>
          {muted.map((m) => (
            <li key={m.key} className="settings-muted-row">
              <span className="settings-muted-name" data-user-data>
                {m.name}
              </span>
              <Button
                aria-label={t("settings.notifications.unmuteLabel", { app: m.name })}
                disabled={disabled || busy.has(m.key)}
                onClick={() => unmute(m.key)}
              >
                {t("settings.notifications.unmute")}
              </Button>
            </li>
          ))}
        </ul>
      )}
      {failures > 0 && (
        <p key={failures} role="alert" className="settings-alert">
          {t("settings.error.save")}
        </p>
      )}
    </fieldset>
  );
}
