import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useT } from "@/lib/i18n-context";
import { useAppVersion } from "./use-app-version";

/**
 * The "Sobre" page (SPEC-0016 §3.12, SPEC-0025 §3.3): one centred card with
 * the name, the version from `get_app_info` (omitted if it fails), the license
 * and a link-style button to the source code, opened by Rust in the user's
 * browser.
 */
export function AboutSection() {
  const t = useT();
  const version = useAppVersion();
  const [failed, setFailed] = useState(0);

  const openSource = () => {
    invoke("open_project_page").then(
      () => setFailed(0),
      (e: unknown) => {
        console.error("open_project_page failed", e);
        setFailed((n) => n + 1);
      },
    );
  };

  return (
    <div className="bb-rows about" data-field="about">
      <p className="about-name">Breathbar</p>
      {version !== null && <p className="bb-row-sub">{t("about.version", { version })}</p>}
      <p className="bb-row-sub">{t("about.license")}</p>
      <Button variant="link" className="about-source" onClick={openSource}>
        {t("about.source")}
      </Button>
      {failed > 0 && (
        <p key={failed} role="alert" className="settings-alert">
          {t("about.error")}
        </p>
      )}
    </div>
  );
}
