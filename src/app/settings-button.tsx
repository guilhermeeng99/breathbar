import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Settings } from "@/components/ui/icons";
import { useT } from "@/lib/i18n-context";

/** The gear and Cmd-, (SPEC-0013 §3.7): Rust hides the panel and opens Settings. */
export function openSettings() {
  invoke("open_settings").catch((error: unknown) => console.error("open_settings failed", error));
}

/**
 * The gear icon button in the footer row, after the two FR-18 links (UX §3,
 * FR-18; icon only since SPEC-0025 §3.2). Its name and tooltip are
 * `footer.settings`.
 */
export function SettingsButton() {
  const t = useT();
  const label = t("footer.settings");
  return (
    <Button variant="icon" onClick={openSettings} aria-label={label} title={label}>
      <Settings className="bb-icon" aria-hidden="true" />
    </Button>
  );
}
