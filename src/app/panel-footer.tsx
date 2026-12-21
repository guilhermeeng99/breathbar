import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Power } from "@/components/ui/icons";
import { useT } from "@/lib/i18n-context";
import { usePanelStore } from "@/stores/panel-store";
import { useUpdateFeed } from "@/stores/update-store";
import { FooterLinks } from "./footer-links";
import { FooterUpdate } from "./footer-update";
import { SettingsButton } from "./settings-button";

function quit() {
  invoke("quit_breathbar").catch((error: unknown) => console.error("quit_breathbar failed", error));
}

/**
 * The footer (FR-18, SPEC-0009 §3.8), outside the scroll area; one row of
 * icon buttons since SPEC-0025 §3.2:
 *
 *   Versão 1.0.1 pronta.       [Reiniciar para atualizar]   ← SPEC-0022 (ready/installing only)
 *   [Activity] [HardDrive] [⚙]                         [⏻]   ← links: SPEC-0012, gear: SPEC-0013
 *   (status line: footer.openFailed)                      ← rendered by FooterLinks
 *
 * The links slot uses `display: contents` (footer.css), so its buttons sit in
 * the row and its status line wraps under it. Each icon button's name and
 * tooltip are the old button text. The links slot is keyed by `viewEpoch`,
 * so a failure message clears with the home-view reset.
 */
export function PanelFooter() {
  const t = useT();
  const viewEpoch = usePanelStore((s) => s.viewEpoch);
  useUpdateFeed();
  const quitLabel = t("panel.quit");
  return (
    <footer className="panel-footer">
      <FooterUpdate />
      <div className="panel-footer-row">
        <div key={viewEpoch} className="panel-footer-links" data-footer-slot="links">
          <FooterLinks />
        </div>
        <div className="panel-footer-settings" data-footer-slot="settings">
          <SettingsButton />
        </div>
        <Button
          variant="icon"
          className="panel-footer-quit"
          onClick={quit}
          aria-label={quitLabel}
          title={quitLabel}
        >
          <Power className="bb-icon" aria-hidden="true" />
        </Button>
      </div>
    </footer>
  );
}
