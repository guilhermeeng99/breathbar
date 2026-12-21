import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import { AboutSection } from "./about-section";

async function show(locale: Locale, info: unknown = { version: "0.4.0" }) {
  vi.mocked(invoke).mockImplementation((cmd) => {
    if (cmd === "get_app_info") return info instanceof Error ? Promise.reject(info) : Promise.resolve(info);
    return Promise.resolve();
  });
  render(
    <LocaleProvider locale={locale}>
      <AboutSection />
    </LocaleProvider>,
  );
  await act(async () => {});
}

afterEach(() => vi.mocked(invoke).mockImplementation(() => Promise.resolve()));

describe("AboutSection (SPEC-0016 AC-9)", () => {
  it.each([
    ["pt-BR", "Versão 0.4.0", "Código aberto, licença MIT.", "Código no GitHub"],
    ["en", "Version 0.4.0", "Open source, MIT license.", "Source on GitHub"],
  ] as const)("%s: name, version, license and the source button in one card", async (locale, version, license, source) => {
    await show(locale);
    expect(document.querySelector(".bb-rows.about")).toContainElement(screen.getByRole("button", { name: source }));
    expect(screen.getByText("Breathbar")).toBeInTheDocument();
    expect(screen.getByText(version)).toBeInTheDocument();
    expect(screen.getByText(license)).toBeInTheDocument();
    vi.mocked(invoke).mockClear();
    fireEvent.click(screen.getByRole("button", { name: source }));
    expect(invoke).toHaveBeenCalledWith("open_project_page");
  });

  it("a failed get_app_info omits the version line", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    await show("en", new Error("boom"));
    expect(screen.queryByText(/^Version/)).toBeNull();
    expect(error).toHaveBeenCalled();
  });

  it("a failed open shows the alert", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    await show("pt-BR");
    vi.mocked(invoke).mockImplementation(() => Promise.reject("notOpened"));
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Código no GitHub" }));
    });
    expect(screen.getByRole("alert")).toHaveTextContent("Não consegui abrir o link.");
  });
});
