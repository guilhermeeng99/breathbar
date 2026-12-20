import { invoke } from "@tauri-apps/api/core";
import { act, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";

type Name = keyof typeof fixtures;

beforeEach(() => {
  resetPanelStore();
  captureListeners();
  mockResizeObserver();
  vi.mocked(invoke).mockResolvedValue(null);
});

function show(name: Name, locale: Locale = "pt-BR") {
  const view = renderPanel({ locale });
  act(() => usePanelStore.getState().accept(fixtures[name]));
  return view;
}

const PREFIX = { critical: "Crítico:", strained: "Pesado:", info: "Informação:" } as const;

describe("why section (AC-13)", () => {
  it.each([
    [
      "snapshot-health-memory",
      [
        "Crítico: Pouca memória: Google Chrome (6,1 GB) e Docker (4,0 GB) usam mais",
        "Pesado: Docker usa o processador em segundo plano há 7 min",
        "Informação: O Mac está ligado há 16 dias. Reiniciar costuma ajudar",
      ],
    ],
    [
      "snapshot-health-cpu",
      [
        "Pesado: Processador muito ocupado há 3 min: Indexação do Spotlight (provavelmente) usa mais temporário",
        "Informação: O Mac está esquentando",
        "Informação: Modo de Pouca Energia ativo: o Mac fica mais lento de propósito",
      ],
    ],
    [
      "snapshot-health-disk",
      ["Pesado: Disco quase cheio: 14 GB livres", "Informação: No ritmo atual, o disco enche em ~8 dias"],
    ],
    ["snapshot-health-diskfull", ["Crítico: Disco cheio: só 3,0 GB realmente livres"]],
    ["snapshot-health-hot", ["Crítico: O Mac está muito quente e reduziu bastante a velocidade"]],
    [
      "snapshot-health-long",
      [
        "Pesado: Pouca memória: Indexação do Spotlight (2,1 GB) e Adobe Creative Cloud Helper Serv… (1,5 GB) usam mais temporário",
      ],
    ],
  ] as const)("%s lists the reasons in DTO order", (name, texts) => {
    show(name);
    const section = screen.getByRole("region", { name: "Por que está assim" });
    const items = section.querySelectorAll("li");
    expect([...items].map((li) => li.textContent?.replace(/\s+/g, " ").trim())).toEqual(texts);
    const reasons = fixtures[name].health.reasons;
    items.forEach((li, i) => {
      const severity = reasons[i]?.severity ?? "info";
      expect(li).toHaveAttribute("data-severity", severity);
      expect(li.textContent?.startsWith(PREFIX[severity])).toBe(true);
      expect(li.querySelector(".sr-only")).toHaveTextContent(PREFIX[severity]);
      const shape = { critical: "alert", strained: "half", info: "outline" }[severity];
      expect(li.querySelector("svg")).toHaveAttribute("data-shape", shape);
      expect(li.querySelector(".bb-chip") !== null).toBe(reasons[i]?.temporary);
    });
  });

  it("the chip is the neutral one", () => {
    show("snapshot-health-long");
    expect(screen.getByText("temporário")).toHaveClass("bb-chip", "bb-chip--neutral");
  });

  it.each([
    ["pt-BR", "Por que está assim", "Nada pesando agora"],
    ["en", "Why it's like this", "Nothing heavy right now"],
  ] as const)("Ok in %s: no list", (locale, title, nothing) => {
    show("snapshot-ok", locale);
    const section = screen.getByRole("region", { name: title });
    expect(section.querySelector("ul")).toBeNull();
    expect(section).toHaveTextContent(nothing);
  });

  it("en sentences and prefixes", () => {
    show("snapshot-health-memory", "en");
    const items = screen.getAllByRole("listitem").map((li) => li.textContent);
    expect(items[0]).toBe("Critical: Low memory: Google Chrome (6.1 GB) and Docker (4.0 GB) use the most");
    expect(items[1]).toBe("Strained: Docker has been using the processor in the background for 7 min");
    expect(items[2]).toBe("Info: Your Mac has been on for 16 days. Restarting usually helps");
  });

  it("is not rendered while loading", () => {
    renderPanel();
    expect(screen.queryByRole("list")).toBeNull();
    expect(screen.queryByRole("heading", { level: 2 })).toBeNull();
  });
});
