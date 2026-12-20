import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Settings } from "@/components/ui/icons";
import { useT } from "@/lib/i18n-context";

/** The gear and Cmd-, (SPEC-0013 §3.7): Rust hides the panel and opens Settings. */
export function openSettings() {
  invoke("open_settings").catch((error: unknown) => console.error("open_settings failed", error));
}

/** `⚙ Ajustes` at the left of the footer's last row (UX §3, FR-18). */
export function SettingsButton() {
  const t = useT();
  return (
    <Button variant="secondary" onClick={openSettings}>
      <Settings className="bb-icon" aria-hidden="true" />
      {t("footer.settings")}
    </Button>
  );
}
