import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useOpenTarget } from "@/hooks/use-open-target";
import { useT } from "@/lib/i18n-context";
import { openActivityMonitor, openSystemSettings } from "@/lib/ipc";

const openStorage = () => openSystemSettings("storage");

type Target = "activityMonitor" | "storageSettings";

/**
 * The footer's FR-18 links (SPEC-0012 §3.7) and SPEC-0009's status line under
 * them, which names the button whose open failed. Rendered in SPEC-0009's
 * links slot, which is keyed by `viewEpoch`, so the message clears on reopen.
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
        variant="link"
        onClick={() => {
          setLast("activityMonitor");
          activity.trigger();
        }}
      >
        {t("footer.activityMonitor")}
      </Button>
      <span aria-hidden="true" className="text-secondary">
        {" · "}
      </span>
      <Button
        variant="link"
        onClick={() => {
          setLast("storageSettings");
          storage.trigger();
        }}
      >
        {t("footer.storageSettings")}
      </Button>
      <p role="status" aria-live="polite" className="panel-footer-status text-secondary">
        {shown ? t("footer.openFailed", { target: t(`footer.${shown}`) }) : ""}
      </p>
    </>
  );
}
