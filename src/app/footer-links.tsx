import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Activity, HardDrive } from "@/components/ui/icons";
import { useOpenTarget } from "@/hooks/use-open-target";
import { useT } from "@/lib/i18n-context";
import { openActivityMonitor, openSystemSettings } from "@/lib/ipc";

const openStorage = () => openSystemSettings("storage");

type Target = "activityMonitor" | "storageSettings";

/**
 * The footer's FR-18 links (SPEC-0012 §3.7) as icon buttons (SPEC-0025 §3.2;
 * name and tooltip are the old button texts), and SPEC-0009's status line,
 * which names the button whose open failed and wraps under the footer row
 * (footer.css). Rendered in SPEC-0009's links slot, which is keyed by
 * `viewEpoch`, so the message clears on reopen.
 */
export function FooterLinks() {
  const t = useT();
  const activity = useOpenTarget(openActivityMonitor);
  const storage = useOpenTarget(openStorage);
  const [last, setLast] = useState<Target>("activityMonitor");
  const failed: Record<Target, boolean> = {
    activityMonitor: activity.failed,
    storageSettings: storage.failed,
  };
  const other: Target = last === "activityMonitor" ? "storageSettings" : "activityMonitor";
  const shown = failed[last] ? last : failed[other] ? other : null;

  return (
    <>
      <Button
        variant="icon"
        aria-label={t("footer.activityMonitor")}
        title={t("footer.activityMonitor")}
        onClick={() => {
          setLast("activityMonitor");
          activity.trigger();
        }}
      >
        <Activity className="bb-icon" aria-hidden="true" />
      </Button>
      <Button
        variant="icon"
        aria-label={t("footer.storageSettings")}
        title={t("footer.storageSettings")}
        onClick={() => {
          setLast("storageSettings");
          storage.trigger();
        }}
      >
        <HardDrive className="bb-icon" aria-hidden="true" />
      </Button>
      <p role="status" aria-live="polite" className="panel-footer-status text-secondary">
        {shown ? t("footer.openFailed", { target: t(`footer.${shown}`) }) : ""}
      </p>
    </>
  );
}
