import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { useT } from "@/lib/i18n-context";
import { usePanelStore } from "@/stores/panel-store";
import { FooterLinks } from "./footer-links";
import { SettingsButton } from "./settings-button";

function quit() {
  invoke("quit_breathbar").catch((error: unknown) => console.error("quit_breathbar failed", error));
}

/**
 * The footer (FR-18, SPEC-0009 §3.8), outside the scroll area:
 *
 *   [Monitor de Atividade] · [Ajustes de Armazenamento]   ← SPEC-0012 (FooterLinks)
 *   (status line: footer.openFailed)                      ← rendered by FooterLinks
 *   [⚙ Ajustes]                     [Sair do Breathbar]   ← gear: SPEC-0013
 *
 * The links row is keyed by `viewEpoch`, so a failure message clears with the
 * home-view reset.
 */
export function PanelFooter() {
  const t = useT();
  const viewEpoch = usePanelStore((s) => s.viewEpoch);
  return (
    <footer className="panel-footer">
      <div key={viewEpoch} className="panel-footer-links" data-footer-slot="links">
        <FooterLinks />
      </div>
      <div className="panel-footer-row">
        <div data-footer-slot="settings">
          <SettingsButton />
        </div>
        <Button variant="secondary" onClick={quit}>
          {t("panel.quit")}
        </Button>
      </div>
    </footer>
  );
}
