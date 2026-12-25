import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Locale } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import type { AccessDto, BlockedPlaceDto } from "@/lib/ipc";
import { resetPanelStore, usePanelStore } from "@/stores/panel-store";
import { mockResizeObserver } from "@/test/resize-observer";
import { captureListeners, fixtures, renderPanel } from "@/test/render-panel";
import { AccessRow } from "./access-row";

/** SPEC-0019 AC-8: `AccessRow({ access })`, props only, both locales. */

const TRASH: BlockedPlaceDto = { category: "trash", part: null, displayPath: "~/.Trash", reason: "fullDiskAccess" };
const MAIL: BlockedPlaceDto = {
  category: "mailMessages",
  part: "mailData",
  displayPath: "~/Library/Mail",
  reason: "fullDiskAccess",
};
const DOWNLOADS: BlockedPlaceDto = {
  category: "downloads",
  part: null,
  displayPath: "~/Downloads",
  reason: "downloadsNotAllowed",
};

function access(places: BlockedPlaceDto[], extra: Partial<AccessDto> = {}): AccessDto {
  return { fda: "denied", awaitingGrant: false, scanned: true, places, blockedCount: places.length, ...extra };
}

function show(a: AccessDto, locale: Locale = "pt-BR") {
  return render(
    <LocaleProvider locale={locale}>
      <AccessRow access={a} />
    </LocaleProvider>,
  );
}

const commands = () => vi.mocked(invoke).mock.calls.filter(([c]) => c !== "get_snapshot" && c !== "get_settings");
const toggle = (name: RegExp) => screen.getByRole("button", { name });

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockResolvedValue(null);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("AccessRow (AC-8)", () => {
  it("renders nothing before a scan or with nothing blocked", () => {
    const { container, rerender } = show(access([TRASH], { scanned: false }));
    expect(container).toBeEmptyDOMElement();
    rerender(
      <LocaleProvider locale="pt-BR">
        <AccessRow access={access([])} />
      </LocaleProvider>,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it.each([
    ["pt-BR", /^Lugares que não consigo ver \(3\)$/, "Abrir Ajustes", "Quais lugares", "Permitir"],
    ["en", /^Places I can't see \(3\)$/, "Open Settings", "Which places", "Allow"],
  ] as const)("%s: collapsed by default, a native disclosure, then the guide", (locale, title, open, list, allow) => {
    const { container } = show(access([TRASH, DOWNLOADS, MAIL]), locale);
    const button = toggle(title);
    expect(button.tagName).toBe("BUTTON"); // Enter and Space activate a native button.
    expect(button).toHaveAttribute("type", "button");
    expect(button).toHaveAttribute("aria-expanded", "false");
    expect(container.querySelector(".access-body")).toBeNull();
    // The icons are decorative.
    for (const svg of button.querySelectorAll("svg")) expect(svg).toHaveAttribute("aria-hidden", "true");
    fireEvent.click(button);
    expect(button).toHaveAttribute("aria-expanded", "true");
    const body = document.getElementById(button.getAttribute("aria-controls") ?? "");
    expect(body).not.toBeNull();
    expect(within(body as HTMLElement).getAllByRole("listitem")).toHaveLength(3); // the three steps
    expect(screen.getByRole("button", { name: open })).toBeInTheDocument();
    const which = screen.getByRole("button", { name: list });
    expect(which).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(which);
    const ul = document.getElementById(which.getAttribute("aria-controls") ?? "");
    expect([...(ul?.querySelectorAll(".access-path") ?? [])].map((p) => p.textContent)).toEqual([
      "~/.Trash",
      "~/Downloads",
      "~/Library/Mail",
    ]);
    const permit = screen.getByRole("button", { name: allow });
    expect(permit.getAttribute("aria-describedby")?.split(" ")).toHaveLength(2);
    // Focus stays on the disclosure button after toggling.
    button.focus();
    fireEvent.click(button);
    expect(document.activeElement).toBe(button);
  });

  it("buttons call their commands", async () => {
    show(access([TRASH, DOWNLOADS, { ...DOWNLOADS, category: "x", reason: "downloadsDenied" }]));
    fireEvent.click(toggle(/^Lugares/));
    fireEvent.click(screen.getByRole("button", { name: "Abrir Ajustes" }));
    fireEvent.click(screen.getByRole("button", { name: "Quais lugares" }));
    fireEvent.click(screen.getByRole("button", { name: "Permitir" }));
    const items = screen.getAllByRole("listitem").filter((li) => li.classList.contains("access-item"));
    const denied = items.at(-1) as HTMLElement;
    expect(denied.textContent).toContain("Privacidade e Segurança › Arquivos e Pastas");
    fireEvent.click(within(denied).getByRole("button", { name: "Abrir Ajustes" }));
    await act(async () => {});
    expect(commands()).toEqual([
      ["open_system_settings", { pane: "fullDiskAccess" }],
      ["allow_downloads"],
      ["open_system_settings", { pane: "filesAndFolders" }],
    ]);
  });

  it("awaiting the grant: Reabrir o Breathbar relaunches", async () => {
    show(access([TRASH], { awaitingGrant: true }), "en");
    fireEvent.click(toggle(/^Places/));
    expect(screen.getByText(/macOS only gives access after Breathbar reopens/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Reopen Breathbar" }));
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    await act(async () => {});
    expect(commands()).toEqual([
      ["relaunch_breathbar"],
      ["open_system_settings", { pane: "fullDiskAccess" }],
    ]);
  });

  it("only system places: the explanation and no action button", () => {
    show(access([{ ...TRASH, category: "appCaches", reason: "system" }]), "en");
    fireEvent.click(toggle(/^Places/));
    expect(screen.getByText("macOS doesn't let any app read these places.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open Settings" })).toBeNull();
  });

  it("more places than listed: 'e mais N'", () => {
    show(access([TRASH], { blockedCount: 4 }));
    fireEvent.click(toggle(/\(4\)$/));
    fireEvent.click(screen.getByRole("button", { name: "Quais lugares" }));
    expect(screen.getByText("e mais 3")).toBeInTheDocument();
  });

  it("a failed command shows storage.openFailed", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValue("notOpened");
    show(access([TRASH]), "en");
    const status = screen.getByRole("status");
    expect(status).toBeEmptyDOMElement();
    fireEvent.click(toggle(/^Places/));
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    await act(async () => {});
    expect(status).toHaveTextContent("Couldn't open System Settings.");
  });

  it("a failed Allow says the change was not saved: it opens nothing", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValue("saveFailed");
    show(access([DOWNLOADS]), "en");
    fireEvent.click(toggle(/^Places/));
    fireEvent.click(screen.getByRole("button", { name: "Which places" }));
    fireEvent.click(screen.getByRole("button", { name: "Allow" }));
    await act(async () => {});
    expect(screen.getByRole("status").textContent).toBe("Couldn't save that change. Try again.");
  });
});

describe("in the storage section", () => {
  let events: ReturnType<typeof captureListeners>;

  beforeEach(() => {
    resetPanelStore();
    events = captureListeners();
    mockResizeObserver();
  });

  it("sits in SPEC-0020's slot (after the list, before the scan line) and resets on panel:hidden", async () => {
    renderPanel({ locale: "pt-BR" });
    act(() => usePanelStore.getState().accept({ ...fixtures["snapshot-access"], seq: 900 }));
    await vi.waitFor(() => expect(events.count("panel:hidden")).toBe(1));
    const region = () => screen.getByRole("region", { name: "Armazenamento" });
    const button = () => within(region()).getByRole("button", { name: /^Lugares que não consigo ver \(3\)$/ });
    const row = region().querySelector(".access");
    expect(row).not.toBeNull();
    // SPEC-0020 §3.3 / SPEC-0025 §3.2: after the category list, before the scan line.
    const list = within(region()).getByRole("list", { name: "Armazenamento" });
    const scanLine = region().querySelector(".scan-line");
    const after = (a: Node, b: Node | null) => a.compareDocumentPosition(b as Node) & Node.DOCUMENT_POSITION_FOLLOWING;
    expect(after(list, row)).toBeTruthy();
    expect(after(row as Node, scanLine)).toBeTruthy();
    fireEvent.click(button());
    expect(button()).toHaveAttribute("aria-expanded", "true");
    events.emit("panel:hidden", null);
    expect(button()).toHaveAttribute("aria-expanded", "false");
  });

  it("is absent while the fixture's access is not scanned", () => {
    renderPanel({ locale: "en" });
    act(() => usePanelStore.getState().accept({ ...fixtures["snapshot-ok"], seq: 901 }));
    expect(screen.queryByRole("button", { name: /^Places I can't see/ })).toBeNull();
  });
});
