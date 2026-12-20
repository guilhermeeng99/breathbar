import { describe, expect, it } from "vitest";
import { createTranslator } from "@/lib/i18n";
import type { AccessDto, BlockedPlaceDto, BlockReason } from "@/lib/ipc";
import { accessRowModel } from "./access";

/** SPEC-0019 AC-7: the row model. */

function place(category: string, reason: BlockReason, displayPath = `~/${category}`): BlockedPlaceDto {
  return { category, part: null, displayPath, reason };
}

function access(places: BlockedPlaceDto[], extra: Partial<AccessDto> = {}): AccessDto {
  return { fda: "denied", awaitingGrant: false, scanned: true, places, blockedCount: places.length, ...extra };
}

const shown = (a: AccessDto) => {
  const m = accessRowModel(a);
  if (m.hidden) throw new Error("hidden");
  return m;
};

describe("accessRowModel (AC-7)", () => {
  it("is hidden before a scan and when nothing is blocked", () => {
    expect(accessRowModel(access([place("trash", "fullDiskAccess")], { scanned: false }))).toEqual({ hidden: true });
    expect(accessRowModel(access([]))).toEqual({ hidden: true });
  });

  it("FDA places, not awaiting: why, optional, three steps, Abrir Ajustes", () => {
    const m = shown(access([place("trash", "fullDiskAccess"), place("appCaches", "system")]));
    expect(m.intro).toBe("fda");
    expect(m.paragraphs).toEqual(["access.whyFda", "access.optional"]);
    expect(m.steps).toEqual(["access.step1", "access.step2", "access.step3"]);
    expect(m.buttons).toEqual([{ action: "openFda", label: "access.openSettings", variant: "primary" }]);
    expect(m.items.map((i) => i.reasonKey)).toEqual(["access.reason.fullDiskAccess", "access.reason.system"]);
  });

  it("FDA places while awaiting the grant: Reabrir first, Abrir Ajustes again", () => {
    const m = shown(access([place("trash", "fullDiskAccess")], { awaitingGrant: true }));
    expect(m.intro).toBe("awaiting");
    expect(m.paragraphs).toEqual(["access.awaiting"]);
    expect(m.steps).toEqual([]);
    expect(m.buttons.map((b) => [b.action, b.variant])).toEqual([
      ["relaunch", "primary"],
      ["openFda", "secondary"],
    ]);
  });

  it("Downloads not allowed: Permitir with the note on that item", () => {
    const m = shown(access([place("downloads", "downloadsNotAllowed", "~/Downloads")]));
    expect(m.intro).toBeNull();
    expect(m.buttons).toEqual([]);
    expect(m.items).toEqual([
      {
        key: "downloads:",
        displayPath: "~/Downloads",
        reasonKey: "access.reason.downloadsNotAllowed",
        action: "allowDownloads",
        noteKey: "access.downloadsNote",
      },
    ]);
  });

  it("Downloads denied: the item names the path and opens Files and Folders", () => {
    const m = shown(access([place("downloads", "downloadsDenied")]));
    const [item] = m.items;
    expect(item?.reasonKey).toBe("access.reason.downloadsDenied");
    expect(item?.action).toBe("filesAndFolders");
  });

  it("only system places: whySystem and no button", () => {
    const m = shown(access([place("appCaches", "system"), place("packageCaches", "system")]));
    expect(m.intro).toBe("system");
    expect(m.paragraphs).toEqual(["access.whySystem"]);
    expect(m.buttons).toEqual([]);
    expect(m.items.every((i) => i.action === null)).toBe(true);
  });

  it("counts every blocked place and the ones beyond the list", () => {
    const m = shown(access([place("trash", "fullDiskAccess")], { blockedCount: 23 }));
    expect(m.count).toBe(23);
    expect(m.more).toBe(22);
    expect(shown(access([place("trash", "fullDiskAccess")])).more).toBe(0);
  });

  it.each([
    ["pt-BR", 1, "Lugares que não consigo ver (1)"],
    ["pt-BR", 3, "Lugares que não consigo ver (3)"],
    ["en", 3, "Places I can't see (3)"],
  ] as const)("title in %s for %i", (locale, count, title) => {
    const places = Array.from({ length: count }, (_, i) => place(`c${i}`, "fullDiskAccess"));
    const m = shown(access(places));
    expect(createTranslator(locale)("access.title", { count: m.count })).toBe(title);
  });
});
