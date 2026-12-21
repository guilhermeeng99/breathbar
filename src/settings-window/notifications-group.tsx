import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useT } from "@/lib/i18n-context";
import { type MutedApp, setAppMuted } from "@/lib/settings";
import { useSettingsStore } from "@/stores/settings-store";
import { Group, SwitchRow } from "./rows";

type Props = {
  enabled: boolean;
  muted: readonly MutedApp[];
  /** A degraded view (the load failed): nothing can be changed. */
  disabled: boolean;
  /** The on/off switch, through the window's serialised save queue. */
  onEnabled: (enabled: boolean) => void;
};

/**
 * The "Notificações" page (SPEC-0015 §3.8, SPEC-0025 §3.3): the on/off switch
 * with its hint, then the "Apps silenciados" group, one row per app with
 * "Voltar a avisar" (`set_app_muted`, `muted: false`). The list stays usable
 * when notifications are off.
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
    <>
      <div className="bb-rows" data-field="notifications">
        <SwitchRow
          label={t("settings.notifications.enabled")}
          sub={t("settings.notifications.hint")}
          checked={enabled}
          disabled={disabled}
          onChange={onEnabled}
        />
      </div>
      <Group label={t("settings.notifications.muted")}>
        {muted.length === 0 ? (
          <p className="bb-rows bb-row bb-row-sub">{t("settings.notifications.mutedEmpty")}</p>
        ) : (
          <ul className="bb-rows" aria-label={t("settings.notifications.muted")}>
            {muted.map((m) => (
              <li key={m.key} className="bb-row">
                <span className="bb-row-title settings-muted-name" data-user-data>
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
      </Group>
    </>
  );
}
