import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import { renderPanel } from "@/test/render-panel";
import { mockResizeObserver } from "@/test/resize-observer";
import { SettingsButton } from "./settings-button";

afterEach(() => vi.unstubAllGlobals());

describe("gear button (AC-9)", () => {
  it.each([
    ["pt-BR", "Ajustes"],
    ["en", "Settings"],
  ] as const)("%s: a Button with the footer.settings text that calls open_settings", (locale: Locale, text) => {
    render(
      <LocaleProvider locale={locale}>
        <SettingsButton />
      </LocaleProvider>,
    );
    const button = screen.getByRole("button", { name: text });
    expect(button).toHaveAttribute("type", "button");
    expect(button).toHaveClass("bb-button", "bb-button--secondary", "bb-hit");
    expect(button.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
    fireEvent.click(button);
    expect(invoke).toHaveBeenCalledWith("open_settings");
  });

  it("sits at the left of the footer's last row", () => {
    mockResizeObserver();
    renderPanel({ locale: "en" });
    const slot = document.querySelector('[data-footer-slot="settings"]');
    expect(slot?.querySelector("button")).toHaveTextContent("Settings");
    expect(slot?.nextElementSibling).toHaveTextContent("Quit");
  });
});
