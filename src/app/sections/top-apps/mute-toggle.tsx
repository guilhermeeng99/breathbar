import { useState } from "react";
import { useT } from "@/lib/i18n-context";
import { setAppMuted } from "@/lib/settings";
import { useSettingsStore } from "@/stores/settings-store";

/** The alert text of a `set_app_muted` rejection (SPEC-0015 §3.8). */
export function muteErrorKey(error: unknown): string {
  if (error === "unknown") return "apps.mute.errorUnknown";
  if (error === "full") return "apps.mute.errorFull";
  return "apps.mute.errorSave";
}

/**
 * "Não avisar sobre este app" (SPEC-0015 §3.8): a native checkbox, drawn as a
 * switch (`role="switch"`, SPEC-0025 §3.4), in every app row's expanded
 * region, checked when the settings list the row's key.
 * One call in flight per row; a rejection reverts it and shows why.
 */
export function MuteToggle({ appKey }: { appKey: string }) {
  const t = useT();
  const stored = useSettingsStore((s) => s.view.settings.mutedApps.some((m) => m.key === appKey));
  /** The value being saved; `null` when idle. */
  const [pending, setPending] = useState<boolean | null>(null);
  /** The last failure's catalog key and a counter (the alert's `key`, re-announced). */
  const [failure, setFailure] = useState<{ key: string; n: number } | null>(null);

  const change = (muted: boolean) => {
    if (pending !== null) return;
    setPending(muted);
    setAppMuted(appKey, muted)
      .then(
        (view) => {
          useSettingsStore.getState().receive(view);
          setFailure(null);
        },
        (error: unknown) => {
          console.error("set_app_muted failed", error);
          setFailure((f) => ({ key: muteErrorKey(error), n: (f?.n ?? 0) + 1 }));
        },
      )
      .finally(() => setPending(null));
  };

  return (
    <div className="mute-toggle">
      <label className="mute-toggle-label bb-hit">
        <span>{t("apps.mute.label")}</span>
        <input
          type="checkbox"
          role="switch"
          className="bb-switch"
          checked={pending ?? stored}
          onChange={(event) => change(event.currentTarget.checked)}
        />
      </label>
      {failure !== null && (
        <p key={failure.n} role="alert" className="mute-toggle-alert text-secondary">
          {t(failure.key)}
        </p>
      )}
    </div>
  );
}
