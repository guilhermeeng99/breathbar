import type { AccessDto, BlockReason } from "@/lib/ipc";

/**
 * The "Lugares que não consigo ver (N)" row model (SPEC-0019 §3.6), pure:
 * which texts, buttons and list items the row shows for an `AccessDto`.
 */

/** What a row button does. */
export type AccessAction = "openFda" | "relaunch";

export type AccessButton = { action: AccessAction; label: string; variant: "primary" | "secondary" };

/** The text block above the list. */
export type AccessIntro =
  /** FDA places, pane not opened yet: why, optional, three steps, Abrir Ajustes. */
  | "fda"
  /** FDA places after the pane was opened: reopen to apply. */
  | "awaiting"
  /** Only places no app can read. */
  | "system"
  /** Only Downloads items: the list says it all. */
  | null;

export type AccessItem = {
  key: string;
  displayPath: string;
  /** `access.reason.*` */
  reasonKey: string;
  /** A per-item button: Permitir (Downloads opt-in) or Abrir Ajustes (Files and Folders). */
  action: "allowDownloads" | "filesAndFolders" | null;
  /** Shown with the action (`access.downloadsNote`). */
  noteKey: string | null;
};

export type AccessRowModel =
  | { hidden: true }
  | {
      hidden: false;
      /** `access.title`'s `{count}`: every blocked place. */
      count: number;
      intro: AccessIntro;
      /** `access.*` keys of the intro paragraphs, in order. */
      paragraphs: string[];
      /** `access.step*` keys (ordered list); empty unless `intro === "fda"`. */
      steps: string[];
      buttons: AccessButton[];
      items: AccessItem[];
      /** Places beyond the list (`access.more`), 0 when all are listed. */
      more: number;
    };

const REASON_KEY: Record<BlockReason, string> = {
  fullDiskAccess: "access.reason.fullDiskAccess",
  downloadsNotAllowed: "access.reason.downloadsNotAllowed",
  downloadsDenied: "access.reason.downloadsDenied",
  system: "access.reason.system",
};

function item(place: AccessDto["places"][number]): AccessItem {
  const base = {
    key: `${place.category}:${place.part ?? ""}`,
    displayPath: place.displayPath,
    reasonKey: REASON_KEY[place.reason],
  };
  switch (place.reason) {
    case "downloadsNotAllowed":
      return { ...base, action: "allowDownloads", noteKey: "access.downloadsNote" };
    case "downloadsDenied":
      return { ...base, action: "filesAndFolders", noteKey: null };
    default:
      return { ...base, action: null, noteKey: null };
  }
}

/** Hidden until a scan finished and while nothing is blocked. */
export function accessRowModel(access: AccessDto): AccessRowModel {
  if (!access.scanned || access.blockedCount === 0) return { hidden: true };
  const reasons = new Set(access.places.map((p) => p.reason));
  const fda = reasons.has("fullDiskAccess");
  const onlySystem = reasons.size === 1 && reasons.has("system");
  let intro: AccessIntro = null;
  if (fda) intro = access.awaitingGrant ? "awaiting" : "fda";
  else if (onlySystem) intro = "system";

  let paragraphs: string[] = [];
  let steps: string[] = [];
  let buttons: AccessButton[] = [];
  if (intro === "fda") {
    paragraphs = ["access.whyFda", "access.optional"];
    steps = ["access.step1", "access.step2", "access.step3"];
    buttons = [{ action: "openFda", label: "access.openSettings", variant: "primary" }];
  } else if (intro === "awaiting") {
    paragraphs = ["access.awaiting"];
    buttons = [
      { action: "relaunch", label: "access.relaunch", variant: "primary" },
      { action: "openFda", label: "access.openSettings", variant: "secondary" },
    ];
  } else if (intro === "system") {
    paragraphs = ["access.whySystem"];
  }

  return {
    hidden: false,
    count: access.blockedCount,
    intro,
    paragraphs,
    steps,
    buttons,
    items: access.places.map(item),
    more: Math.max(0, access.blockedCount - access.places.length),
  };
}
