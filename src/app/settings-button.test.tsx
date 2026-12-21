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
  ] as const)("%s: an icon Button named and titled footer.settings that calls open_settings", (locale: Locale, text) => {
    render(
      <LocaleProvider locale={locale}>
        <SettingsButton />
      </LocaleProvider>,
    );
    const button = screen.getByRole("button", { name: text });
    expect(button).toHaveAttribute("type", "button");
    expect(button).toHaveClass("bb-button", "bb-button--icon", "bb-hit");
    expect(button).toHaveAttribute("title", text);
    expect(button).toHaveTextContent("");
    expect(button.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
    fireEvent.click(button);
    expect(invoke).toHaveBeenCalledWith("open_settings");
  });

  it("follows the two links in the footer row, before Quit (SPEC-0025 §3.2)", () => {
    mockResizeObserver();
    renderPanel({ locale: "en" });
    const slot = document.querySelector('[data-footer-slot="settings"]');
    expect(slot?.querySelector("button")).toHaveAccessibleName("Settings");
    expect(slot?.previousElementSibling).toHaveAttribute("data-footer-slot", "links");
    expect(slot?.nextElementSibling).toHaveAccessibleName("Quit Breathbar");
  });
});
