import { TILES } from "../demo/app-icons";

/** The colours of the drawing, read from base.css so that they follow the theme of the page. */
export interface Palette {
  ok: string;
  strained: string;
  /** The colour of the icon in the menu bar while all is good. */
  icon: string;
  line: string;
  /** The outlines the ring leaves behind. */
  trail: string;
  /** Behind everything while the ring is under strain. */
  paper: string;
  tiles: Readonly<Record<string, readonly [colour: string, letter: string]>>;
  letter: string;
}

const NAMES = { ok: "--ring-ok", strained: "--ring-strained", icon: "--fg", line: "--list-line", trail: "--trail", paper: "--warm" } as const;

/** Windows contrast themes choose the page's colours, so the drawing takes theirs. */
const CONTRAST: Palette = {
  ok: "CanvasText",
  strained: "Highlight",
  icon: "CanvasText",
  line: "GrayText",
  trail: "GrayText",
  paper: "Canvas",
  tiles: Object.fromEntries(Object.entries(TILES).map(([key, [, letter]]) => [key, ["LinkText", letter]])),
  letter: "Canvas",
};

export function readPalette(): Palette {
  if (matchMedia("(forced-colors: active)").matches) return CONTRAST;
  const css = getComputedStyle(document.documentElement);
  const read = (name: string) => css.getPropertyValue(name).trim();
  return {
    ok: read(NAMES.ok),
    strained: read(NAMES.strained),
    icon: read(NAMES.icon),
    line: read(NAMES.line),
    trail: read(NAMES.trail),
    paper: read(NAMES.paper),
    tiles: TILES,
    letter: "#ffffff",
  };
}
