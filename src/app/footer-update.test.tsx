import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import type { UpdateStatus } from "@/lib/update";
import { resetUpdateStore, useUpdateStore } from "@/stores/update-store";
import { FooterUpdate } from "./footer-update";
import { PanelFooter } from "./panel-footer";

/** SPEC-0022 AC-10: the panel footer's update row. */

function show(status: UpdateStatus | null, locale: Locale = "pt-BR") {
  if (status !== null) useUpdateStore.getState().receive(status);
  return render(
    <LocaleProvider locale={locale}>
      <FooterUpdate />
    </LocaleProvider>,
  );
}

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockResolvedValue(undefined);
});

afterEach(() => resetUpdateStore());

describe("FooterUpdate", () => {
  it.each<UpdateStatus | null>([
    null,
    { state: "unavailable", why: "devBuild" },
    { state: "idle", last: null },
    { state: "idle", last: "failed" },
    { state: "checking" },
    { state: "downloading", version: "1.0.1" },
  ])("hidden in %j", (status) => {
    const { container } = show(status);
    expect(container).toBeEmptyDOMElement();
  });

  it.each([
    ["pt-BR", "Versão 1.0.1 pronta.", "Reiniciar para atualizar"],
    ["en", "Version 1.0.1 is ready.", "Restart to update"],
  ] as const)("%s: ready shows the version and the restart button", async (locale, text, button) => {
    show({ state: "ready", version: "1.0.1", installError: false }, locale);
    expect(screen.getByText(text)).toBeInTheDocument();
    const b = screen.getByRole("button", { name: button });
    expect(b).toBeEnabled();
    expect(b).not.toHaveAttribute("aria-busy");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(document.querySelector("[aria-live]")).toBeNull();
    await act(async () => {
      fireEvent.click(b);
    });
    expect(vi.mocked(invoke).mock.calls).toEqual([["apply_update"]]);
  });

  it("installing: disabled and busy, with the updating text", () => {
    show({ state: "installing", version: "1.0.1" });
    const b = screen.getByRole("button", { name: "Atualizando…" });
    expect(b).toBeDisabled();
    expect(b).toHaveAttribute("aria-busy", "true");
  });

  it("an install error shows the alert line and keeps the button", () => {
    show({ state: "ready", version: "1.0.1", installError: true });
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Não consegui instalar a atualização. O Breathbar continua na versão atual.",
    );
    expect(screen.getByRole("button", { name: "Reiniciar para atualizar" })).toBeEnabled();
  });

  it("a rejected apply is logged, not thrown", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValueOnce("notReady");
    show({ state: "ready", version: "1.0.1", installError: false });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Reiniciar para atualizar" }));
    });
    expect(error).toHaveBeenCalledWith("apply_update failed", "notReady");
    error.mockRestore();
  });
});

describe("PanelFooter slot", () => {
  it("the update row sits above the links and comes first in Tab order", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    useUpdateStore.getState().receive({ state: "ready", version: "1.0.1", installError: false });
    render(
      <LocaleProvider locale="en">
        <PanelFooter />
      </LocaleProvider>,
    );
    const buttons = screen.getAllByRole("button").map((b) => b.textContent);
    expect(buttons[0]).toBe("Restart to update");
    const slots = [...document.querySelectorAll("[data-footer-slot]")].map((e) => e.getAttribute("data-footer-slot"));
    expect(slots).toEqual(["update", "links", "settings"]);
    vi.mocked(console.error).mockRestore();
  });

  it("is one row of icon buttons in Tab order, Quit last (SPEC-0025 §3.2)", () => {
    render(
      <LocaleProvider locale="pt-BR">
        <PanelFooter />
      </LocaleProvider>,
    );
    const buttons = screen.getAllByRole("button");
    expect(buttons.map((b) => b.getAttribute("aria-label"))).toEqual([
      "Monitor de Atividade",
      "Ajustes de Armazenamento",
      "Ajustes",
      "Sair do Breathbar",
    ]);
    for (const b of buttons) {
      expect(b).toHaveClass("bb-button--icon");
      expect(b).toHaveAttribute("title", b.getAttribute("aria-label"));
      expect(b).toHaveTextContent("");
      expect(b.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
    }
    const row = document.querySelector(".panel-footer-row");
    expect(buttons.every((b) => row?.contains(b))).toBe(true);
    expect(row?.querySelector('[role="status"]')).toBeEmptyDOMElement();
  });
});
