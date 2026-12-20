import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef } from "react";
import { LevelShape } from "@/app/sections/verdict/level-shape";
import { LoginItemSwitch } from "@/components/login-item-switch";
import { Button } from "@/components/ui/button";
import { useSettingsEditor } from "@/hooks/use-settings-editor";
import type { Level } from "@/lib/ipc";
import { useT } from "@/lib/i18n-context";
import { LanguageFieldset } from "@/settings-window/language-fieldset";

/** `onboarding_ready` is called once per WebView, also under StrictMode. */
let readySent = false;

/** Tests: a fresh WebView. */
export function resetOnboardingReady() {
  readySent = false;
}

function command(name: string, args?: Record<string, unknown>) {
  invoke(name, args).catch((error: unknown) => console.error(`${name} failed`, error));
}

const LEVELS: readonly Level[] = ["ok", "strained", "critical"];

/**
 * The first-launch screen (FR-64, SPEC-0016 §3.11, UX §5): what Breathbar
 * does, the three states by shape and word (never colour alone, NFR-5), the
 * privacy promise, launch at login, the language, and "Começar", which closes
 * the window and opens the panel under the menu bar icon.
 */
export function OnboardingApp() {
  const t = useT();
  const { shown, degraded, saveFailures, pick } = useSettingsEditor();
  const heading = useRef<HTMLHeadingElement | null>(null);

  const focusHeading = useCallback(() => heading.current?.focus(), []);

  // Initial focus on the heading (VoiceOver starts at the top), then show.
  useEffect(() => {
    focusHeading();
    if (!readySent) {
      readySent = true;
      command("onboarding_ready");
    }
    const onFocus = () => {
      if (document.activeElement === document.body || document.activeElement === null) focusHeading();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [focusHeading]);

  // Cmd-W closes (counts as seen, no panel), Cmd-Q quits. Esc does nothing.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey) return;
      const key = event.key.toLowerCase();
      if (key === "w") {
        event.preventDefault();
        command("finish_onboarding", { showPanel: false });
      } else if (key === "q") {
        event.preventDefault();
        command("quit_breathbar");
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  return (
    // The content scrolls; "Get started" sits in a footer outside it, so it is
    // never clipped, whatever the text size, language or screen (SPEC-0016 §8).
    <main className="onboarding-window">
      <div className="settings-scroll">
        <div className="settings-content onboarding">
          <h1 ref={heading} tabIndex={-1} className="onboarding-title">
            {t("onboarding.title")}
          </h1>
          <p>{t("onboarding.intro")}</p>
          <p>{t("onboarding.statesIntro")}</p>
          <ul className="onboarding-states">
            {LEVELS.map((level) => (
              <li key={level} className="onboarding-state">
                <LevelShape level={level} />
                <span>
                  <strong>{t(`tray.level.${level}`)}</strong> {t(`onboarding.state.${level}`)}
                </span>
              </li>
            ))}
          </ul>
          <p>{t("onboarding.privacy")}</p>
          <LoginItemSwitch />
          <LanguageFieldset checked={shown.language} disabled={degraded} onPick={pick} />
          {saveFailures > 0 && (
            <p key={saveFailures} role="alert" className="settings-alert">
              {t("settings.error.save")}
            </p>
          )}
          <p className="settings-note onboarding-later">{t("onboarding.later")}</p>
        </div>
      </div>
      <div className="onboarding-actions">
        <Button variant="primary" onClick={() => command("finish_onboarding", { showPanel: true })}>
          {t("onboarding.start")}
        </Button>
      </div>
    </main>
  );
}
