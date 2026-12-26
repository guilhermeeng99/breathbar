import { invoke } from "@tauri-apps/api/core";
import { type ReactNode, useCallback, useEffect, useId, useRef, useState } from "react";
import { useSettingsEditor } from "@/hooks/use-settings-editor";
import { useT } from "@/lib/i18n-context";
import { isCommand } from "@/lib/shortcut";
import { AboutSection } from "./about-section";
import { GeneralPage } from "./general-page";
import { MenuBarPage } from "./menu-bar-page";
import { NotificationsGroup } from "./notifications-group";
import { PAGES, type PageId, Sidebar } from "./sidebar";
import { StorageFieldset } from "./storage-fieldset";
import { UpdatesGroup } from "./updates-group";

/** `settings_ready` is called once per WebView, also under StrictMode. */
let readySent = false;
/** The page a new window opens on; only the dev preview changes it. */
let firstPage: PageId = "general";

/** Tests: a fresh WebView. */
export function resetSettingsReady() {
  readySent = false;
  firstPage = "general";
}

/** Dev preview (`?page=`) and tests: the page the next window opens on. */
export function setFirstSettingsPage(page: PageId) {
  firstPage = page;
}

function command(name: string) {
  invoke(name).catch((error: unknown) => console.error(`${name} failed`, error));
}

/**
 * The Settings window (SPEC-0013 §3.10, UX §4), laid out as a sidebar and
 * pages (SPEC-0025 §3.3): General (text size, language, launch at login,
 * SPEC-0016), Menu bar (display mode, the mode C metric and the mode D notch
 * note, SPEC-0017), Notifications (SPEC-0015), Storage (SPEC-0019 §3.7),
 * Updates (SPEC-0022 §3.7) and About (SPEC-0016). Only the selected page is
 * rendered, under its `h1`. A choice applies at once through the shared save
 * queue (`useSettingsEditor`); the load or save error line sits at the top of
 * the content. Initial focus: the selected sidebar item.
 */
export function SettingsApp() {
  const t = useT();
  const { shown, degraded, saveFailures, pick } = useSettingsEditor();
  const [page, setPage] = useState<PageId>(firstPage);
  const selected = useRef<HTMLButtonElement | null>(null);
  const content = useRef<HTMLElement | null>(null);
  const titleId = useId();

  /** A new page starts at its top. */
  const select = (next: PageId) => {
    setPage(next);
    if (content.current) content.current.scrollTop = 0;
  };

  const focusFirst = useCallback(() => {
    selected.current?.focus();
  }, []);

  // Initial focus, then show the window (once per WebView).
  useEffect(() => {
    focusFirst();
    if (!readySent) {
      readySent = true;
      command("settings_ready");
    }
    const onFocus = () => {
      if (document.activeElement === document.body || document.activeElement === null) focusFirst();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [focusFirst]);

  // Cmd-W closes, Cmd-Q quits (no app menu); Ctrl off macOS. Esc does nothing.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!isCommand(event)) return;
      const key = event.key.toLowerCase();
      if (key === "w") {
        event.preventDefault();
        command("close_settings");
      } else if (key === "q") {
        event.preventDefault();
        command("quit_breathbar");
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  let alert: ReactNode = null;
  if (degraded) alert = t("settings.error.load");
  else if (saveFailures > 0) alert = t("settings.error.save");

  let body: ReactNode;
  switch (page) {
    case "general":
      body = <GeneralPage shown={shown} disabled={degraded} onPick={pick} />;
      break;
    case "menubar":
      body = <MenuBarPage shown={shown} disabled={degraded} onPick={pick} />;
      break;
    case "notifications":
      body = (
        <NotificationsGroup
          enabled={shown.notificationsEnabled}
          muted={shown.mutedApps}
          disabled={degraded}
          onEnabled={(on) => pick("notificationsEnabled", on)}
        />
      );
      break;
    case "storage":
      body = (
        <StorageFieldset
          scanDownloads={shown.scanDownloads}
          scanNodeModules={shown.scanNodeModules}
          disabled={degraded}
          onToggle={pick}
        />
      );
      break;
    case "updates":
      body = (
        <UpdatesGroup
          autoCheck={shown.autoCheckUpdates}
          disabled={degraded}
          onAutoCheck={(on) => pick("autoCheckUpdates", on)}
        />
      );
      break;
    case "about":
      body = <AboutSection />;
      break;
  }
  const title = PAGES.find((p) => p.id === page)?.title ?? "settings.page.general";

  return (
    <div className="settings-window">
      <Sidebar page={page} onSelect={select} selectedRef={selected} />
      <main ref={content} className="settings-main" aria-labelledby={titleId}>
        {alert !== null && (
          <p key={saveFailures} role="alert" className="settings-alert">
            {alert}
          </p>
        )}
        <h1 id={titleId} className="settings-title">
          {t(title)}
        </h1>
        {body}
      </main>
    </div>
  );
}
