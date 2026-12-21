import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef } from "react";
import { LevelShape } from "@/app/sections/verdict/level-shape";
import { LoginItemSwitch } from "@/components/login-item-switch";
import { Button } from "@/components/ui/button";
import { Lock } from "@/components/ui/icons";
import { useSettingsEditor } from "@/hooks/use-settings-editor";
import type { Level } from "@/lib/ipc";
import { useT } from "@/lib/i18n-context";
import { LanguageRow } from "./language-row";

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
 * language and launch at login, the privacy promise, and "Começar", which
 * closes the window and opens the panel under the menu bar icon. Laid out as
 * cards of rows with little text (SPEC-0025 §3.1).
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
          <header className="onboarding-header">
            <h1 ref={heading} tabIndex={-1} className="onboarding-title">
              {t("onboarding.title")}
            </h1>
            <p className="onboarding-intro">{t("onboarding.intro")}</p>
          </header>
          <section aria-labelledby="onboarding-states-label">
            <h2 id="onboarding-states-label" className="bb-group-label">
              {t("onboarding.statesIntro")}
            </h2>
            <ul className="bb-rows onboarding-states">
              {LEVELS.map((level) => (
                <li key={level} className="bb-row onboarding-state">
                  <LevelShape level={level} />
                  <span className="bb-row-text">
                    <strong className="bb-row-title">{t(`tray.level.${level}`)}</strong>
                    <span className="bb-row-sub">{t(`onboarding.state.${level}`)}</span>
                  </span>
                </li>
              ))}
            </ul>
          </section>
          <div className="bb-rows onboarding-settings">
            <LanguageRow checked={shown.language} disabled={degraded} onPick={pick} />
            <LoginItemSwitch />
          </div>
          {saveFailures > 0 && (
            <p key={saveFailures} role="alert" className="settings-alert">
              {t("settings.error.save")}
            </p>
          )}
          <p className="onboarding-note">
            <Lock aria-hidden="true" className="onboarding-note-icon" />
            <span>{t("onboarding.privacy")}</span>
          </p>
          <p className="onboarding-note">{t("onboarding.later")}</p>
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
