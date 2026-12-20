import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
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
 * The footer (FR-18, SPEC-0009 §3.8), outside the scroll area:
 *
 *   Versão 1.0.1 pronta.       [Reiniciar para atualizar]   ← SPEC-0022 (ready/installing only)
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
  useUpdateFeed();
  return (
    <footer className="panel-footer">
      <FooterUpdate />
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
