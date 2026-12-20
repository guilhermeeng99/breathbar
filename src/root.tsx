import type { ComponentType } from "react";
import { PanelApp } from "@/app/panel-app";
import { LocaleProvider } from "@/lib/i18n-context";
import { OnboardingApp } from "@/onboarding-window/onboarding-app";
import { SettingsApp } from "@/settings-window/settings-app";
import { selectLocale, useSettingsStore } from "@/stores/settings-store";

/** The app of a window label (SPEC-0013 §3.9, SPEC-0016 §3.9). Any other label fails loudly. */
export function pickRoot(label: string): ComponentType {
  if (label === "main") return PanelApp;
  if (label === "settings") return SettingsApp;
  if (label === "onboarding") return OnboardingApp;
  throw new Error(`no app for window "${label}"`);
}

/**
 * The picked app under SPEC-0009's `LocaleProvider`, fed by the settings
 * store: a `settings:changed` re-renders every `useT()` user in place.
 */
export function Root({ label }: { label: string }) {
  const locale = useSettingsStore(selectLocale);
  const App = pickRoot(label);
  return (
    <LocaleProvider locale={locale}>
      <App />
    </LocaleProvider>
  );
}
