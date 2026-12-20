import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { useT } from "@/lib/i18n-context";

function isAppInfo(v: unknown): v is { version: string } {
  return typeof v === "object" && v !== null && typeof (v as { version?: unknown }).version === "string";
}

/**
 * "Sobre" (SPEC-0016 §3.12): the name, the version from `get_app_info`
 * (omitted if it fails), the license and a link-style button to the source
 * code, opened by Rust in the user's browser.
 */
export function AboutSection() {
  const t = useT();
  const [version, setVersion] = useState<string | null>(null);
  const [failed, setFailed] = useState(0);

  useEffect(() => {
    let gone = false;
    invoke<unknown>("get_app_info").then(
      (info) => {
        if (!isAppInfo(info)) console.error("get_app_info returned an unexpected value", info);
        else if (!gone) setVersion(info.version);
      },
      (e: unknown) => console.error("get_app_info failed", e),
    );
    return () => {
      gone = true;
    };
  }, []);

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
    <fieldset className="settings-group about" data-field="about">
      <legend className="settings-legend">{t("about.legend")}</legend>
      <p className="about-line">Breathbar</p>
      {version !== null && <p className="about-line">{t("about.version", { version })}</p>}
      <p className="about-line">{t("about.license")}</p>
      <Button variant="link" className="about-source" onClick={openSource}>
        {t("about.source")}
      </Button>
      {failed > 0 && (
        <p key={failed} role="alert" className="settings-alert">
          {t("about.error")}
        </p>
      )}
    </fieldset>
  );
}
