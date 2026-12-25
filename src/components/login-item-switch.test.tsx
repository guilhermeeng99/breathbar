import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import { LoginItemSwitch } from "./login-item-switch";

const system = vi.hoisted(() => ({ os: "macos" }));
vi.mock("@/lib/os", async (original) => ({
  ...(await original<typeof import("@/lib/os")>()),
  get OS() {
    return system.os;
  },
}));

const TEXT = {
  "pt-BR": {
    label: "Abrir ao iniciar sessão",
    hint: "O Breathbar abre sozinho quando você entra no Mac.",
    note: "O macOS está impedindo que o Breathbar abra sozinho.",
    button: "Abrir Itens de Início de Sessão",
    unavailable: "Disponível só no app instalado.",
    error: "Não consegui mudar isso.",
  },
  en: {
    label: "Open at login",
    hint: "Breathbar opens by itself when you log in.",
    note: "macOS is keeping Breathbar from opening by itself.",
    button: "Open Login Items",
    unavailable: "Only available in the installed app.",
    error: "Couldn't change that.",
  },
} as const;

type Reply = string | Promise<string>;

/** `get_login_item` returns `state`; `set_login_item` returns `onSet(enabled)`. */
function mockService(state: string, onSet: (enabled: boolean) => Reply = () => state) {
  vi.mocked(invoke).mockImplementation((cmd, args) => {
    if (cmd === "get_login_item") return Promise.resolve(state);
    if (cmd === "set_login_item") return Promise.resolve(onSet((args as { enabled: boolean }).enabled));
    return Promise.resolve();
  });
}

async function show(locale: Locale = "pt-BR") {
  render(
    <LocaleProvider locale={locale}>
      <LoginItemSwitch />
    </LocaleProvider>,
  );
  await act(async () => {});
  return screen.getByRole("switch", { name: TEXT[locale].label });
}

afterEach(() => {
  system.os = "macos";
  vi.mocked(invoke).mockImplementation(() => Promise.resolve());
});

const sets = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "set_login_item");

describe("LoginItemSwitch (SPEC-0016 AC-7)", () => {
  it.each(["pt-BR", "en"] as const)("%s: a switch with its label and hint, checked only for on", async (locale) => {
    mockService("off");
    const sw = await show(locale);
    expect(sw).not.toBeChecked();
    expect(sw).toHaveAccessibleDescription(TEXT[locale].hint);
    expect(sw).toBeEnabled();
  });

  it("is a switch row: the title labels it, the hint is the subtitle (SPEC-0025 §3.3)", async () => {
    mockService("off");
    const sw = await show();
    expect(sw).toHaveClass("bb-switch");
    const row = sw.closest(".bb-row");
    expect(row?.querySelector(".bb-row-title")).toHaveTextContent(TEXT["pt-BR"].label);
    expect(row?.querySelector(".bb-row-sub")).toHaveTextContent(TEXT["pt-BR"].hint);
    fireEvent.click(screen.getByText(TEXT["pt-BR"].label));
    expect(sets()).toEqual([["set_login_item", { enabled: true }]]);
    await act(async () => {});
  });

  it("on is checked; clicking sends enabled false", async () => {
    mockService("on", () => "off");
    const sw = await show();
    expect(sw).toBeChecked();
    await act(async () => {
      fireEvent.click(sw);
    });
    expect(sets()).toEqual([["set_login_item", { enabled: false }]]);
    expect(sw).not.toBeChecked();
  });

  it("clicking off sends enabled true and is disabled while pending", async () => {
    let resolve: (v: string) => void = () => {};
    mockService("off", () => new Promise((r) => (resolve = r)));
    const sw = await show();
    fireEvent.click(sw);
    expect(sets()).toEqual([["set_login_item", { enabled: true }]]);
    expect(sw).toBeDisabled();
    expect(sw).toHaveAttribute("aria-busy", "true");
    await act(async () => resolve("on"));
    expect(sw).toBeEnabled();
    expect(sw).toBeChecked();
  });

  it.each(["pt-BR", "en"] as const)("%s: needsApproval shows the note and the button", async (locale) => {
    mockService("needsApproval");
    const sw = await show(locale);
    expect(sw).not.toBeChecked();
    const ids = sw.getAttribute("aria-describedby")?.split(" ") ?? [];
    expect(ids).toHaveLength(2);
    expect(document.getElementById(ids[1] ?? "")?.textContent).toContain(TEXT[locale].note);
    vi.mocked(invoke).mockClear();
    fireEvent.click(screen.getByRole("button", { name: TEXT[locale].button }));
    expect(invoke).toHaveBeenCalledWith("open_login_items_settings");
  });

  it.each(["pt-BR", "en"] as const)("%s: unavailable disables it with its hint", async (locale) => {
    mockService("unavailable");
    const sw = await show(locale);
    expect(sw).toBeDisabled();
    expect(sw).toHaveAccessibleDescription(TEXT[locale].unavailable);
  });

  it.each(["pt-BR", "en"] as const)("%s: a rejection shows the alert with the button", async (locale) => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "get_login_item") return Promise.resolve("off");
      if (cmd === "set_login_item") return Promise.reject("signature");
      return Promise.resolve();
    });
    const sw = await show(locale);
    await act(async () => {
      fireEvent.click(sw);
    });
    expect(screen.getByRole("alert")).toHaveTextContent(TEXT[locale].error);
    expect(screen.getByRole("button", { name: TEXT[locale].button })).toBeInTheDocument();
    expect(sw).not.toBeChecked();
  });

  // Code review fix: a second failure in a row must be announced again.
  it("each failure remounts the alert", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "get_login_item") return Promise.resolve("off");
      if (cmd === "set_login_item") return Promise.reject("failed");
      return Promise.resolve();
    });
    const sw = await show();
    await act(async () => {
      fireEvent.click(sw);
    });
    const first = screen.getByRole("alert");
    await act(async () => {
      fireEvent.click(sw);
    });
    const second = screen.getByRole("alert");
    expect(second).toHaveTextContent(TEXT["pt-BR"].error);
    expect(second).not.toBe(first);
  });

  // Code review fix: no guessed "off" before macOS answers.
  it("is disabled until the first read answers", async () => {
    let answer: (v: string) => void = () => {};
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "get_login_item") return new Promise((r) => (answer = r as (v: string) => void));
      return Promise.resolve("off");
    });
    render(
      <LocaleProvider locale="pt-BR">
        <LoginItemSwitch />
      </LocaleProvider>,
    );
    const sw = screen.getByRole("switch", { name: TEXT["pt-BR"].label });
    expect(sw).toBeDisabled();
    expect(sw).toHaveAttribute("aria-busy", "true");
    fireEvent.click(sw);
    expect(sets()).toEqual([]);
    await act(async () => answer("on"));
    expect(sw).toBeEnabled();
    expect(sw).toBeChecked();
  });
});

/** SPEC-0035 AC-6. */
describe("LoginItemSwitch off macOS", () => {
  async function shownOn(os: string, state: string) {
    system.os = os;
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockImplementation((cmd) => {
      if (cmd === "get_login_item") return Promise.resolve(state);
      if (cmd === "set_login_item") return Promise.reject("failed");
      return Promise.resolve();
    });
    render(
      <LocaleProvider locale="en">
        <LoginItemSwitch />
      </LocaleProvider>,
    );
    await act(async () => {});
    return screen.getByRole("switch");
  }

  it("windows: turned off in Task Manager shows the note and the button", async () => {
    const sw = await shownOn("windows", "needsApproval");
    expect(sw).toHaveAccessibleName("Start with Windows");
    expect(sw).not.toBeChecked();
    expect(sw).toHaveAccessibleDescription(/Settings › Apps › Startup/);
    fireEvent.click(screen.getByRole("button", { name: "Open Startup settings" }));
    expect(invoke).toHaveBeenCalledWith("open_login_items_settings");
  });

  it("linux: no button, whatever happens", async () => {
    const sw = await shownOn("linux", "off");
    expect(sw).toHaveAccessibleName("Open at login");
    await act(async () => {
      fireEvent.click(sw);
    });
    expect(screen.getByRole("alert")).toHaveTextContent("Couldn't change that. Try again.");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("linux: no button for a state it never sends", async () => {
    await shownOn("linux", "needsApproval");
    expect(screen.queryByRole("button")).toBeNull();
  });
});
