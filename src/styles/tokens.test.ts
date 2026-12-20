import { describe, expect, it } from "vitest";
import { applyTextSize } from "@/lib/text-size";
import storageCss from "./storage.css?raw";
import tokensCss from "./tokens.css?raw";

/** Every .tsx/.css source under src/, for the no-hex rule. */
const sources = import.meta.glob<string>("/src/**/*.{tsx,css}", {
  query: "?raw",
  import: "default",
  eager: true,
});

type Tokens = Record<string, string>;

function declarations(body: string): Tokens {
  const out: Tokens = {};
  for (const m of body.matchAll(/(--bb-[\w-]+)\s*:\s*([^;]+);/g)) out[m[1] ?? ""] = (m[2] ?? "").trim();
  return out;
}

/** The `:root { … }` body inside the block that starts at `header`. */
function block(header: string): Tokens {
  const start = tokensCss.indexOf(header);
  if (start < 0) throw new Error(`missing block ${header}`);
  const body = /:root\s*\{([^}]*)\}/.exec(tokensCss.slice(start))?.[1];
  if (body === undefined) throw new Error(`no :root in ${header}`);
  return declarations(body);
}

const light = block(":root {");
const dark = { ...light, ...block("@media (prefers-color-scheme: dark)") };
const moreLight = { ...light, ...block("@media (prefers-contrast: more) and (prefers-color-scheme: light)") };
const moreDark = { ...dark, ...block("@media (prefers-contrast: more) and (prefers-color-scheme: dark)") };
const modes = { light, dark, moreLight, moreDark };

function luminance(hex: string): number {
  const m = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!m?.[1]) throw new Error(`not a 6-digit hex colour: ${hex}`);
  const channels = [0, 2, 4].map((i) => Number.parseInt(m[1]?.slice(i, i + 2) ?? "", 16) / 255);
  const [r = 0, g = 0, b = 0] = channels.map((c) =>
    c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return ((hi ?? 0) + 0.05) / ((lo ?? 0) + 0.05);
}

const LEVELS = ["--bb-level-ok", "--bb-level-strained", "--bb-level-critical"];
/** [foreground, background] pairs (SPEC-0009 AC-14). Sections add theirs here. */
const TEXT: [string, string][] = [
  ["--bb-fg", "--bb-card"],
  ["--bb-muted", "--bb-card"],
  ["--bb-link", "--bb-card"],
  ...LEVELS.map((l): [string, string] => [l, "--bb-card"]),
  ["--bb-fg", "--bb-button"],
  ["--bb-on-accent", "--bb-accent"],
  ["--bb-chip-strained-fg", "--bb-chip-strained-bg"],
  ["--bb-chip-critical-fg", "--bb-chip-critical-bg"],
];
const NON_TEXT: [string, string][] = [
  ["--bb-focus", "--bb-card"],
  ["--bb-focus", "--bb-button"],
  ...LEVELS.flatMap((l): [string, string][] => [
    [l, "--bb-meter-track"],
    [l, "--bb-card"],
  ]),
  ["--bb-meter-fill", "--bb-meter-track"],
  ["--bb-meter-fill", "--bb-card"],
  ["--bb-meter-border", "--bb-card"],
  // SPEC-0012 §3.5: used and stripe colour per level vs free and card; border vs card.
  ...["--bb-storage-used", ...LEVELS.slice(1)].flatMap((l): [string, string][] => [
    [l, "--bb-storage-free"],
    [l, "--bb-card"],
  ]),
  ["--bb-storage-border", "--bb-card"],
];
const SEVEN: [string, string][] = [...LEVELS, "--bb-link"].map((t) => [t, "--bb-card"]);

function pair(tokens: Tokens, [fg, bg]: [string, string]): number {
  const a = tokens[fg];
  const b = tokens[bg];
  if (!a || !b) throw new Error(`missing ${fg} or ${bg}`);
  return contrast(a, b);
}

describe("contrast (AC-14)", () => {
  for (const [mode, tokens] of Object.entries(modes)) {
    it.each(TEXT)(`${mode}: text %s on %s ≥ 4.5`, (fg, bg) => {
      expect(pair(tokens, [fg, bg])).toBeGreaterThanOrEqual(4.5);
    });
    it.each(NON_TEXT)(`${mode}: %s on %s ≥ 3`, (fg, bg) => {
      expect(pair(tokens, [fg, bg])).toBeGreaterThanOrEqual(3);
    });
  }

  for (const mode of ["moreLight", "moreDark"] as const) {
    it.each(SEVEN)(`${mode}: %s on %s ≥ 7`, (fg, bg) => {
      expect(pair(modes[mode], [fg, bg])).toBeGreaterThanOrEqual(7);
    });
  }

  it("colour tokens are hex; alpha only for border and shadow", () => {
    for (const tokens of Object.values(modes)) {
      for (const [name, value] of Object.entries(tokens)) {
        if (name === "--bb-border" || name === "--bb-shadow") continue;
        if (/^(rgb|hsl|oklch|color)\(/.test(value)) throw new Error(`${name}: ${value}`);
        if (value.startsWith("#")) expect(value, name).toMatch(/^#[0-9a-f]{6}$/i);
      }
    }
  });

  it("no hex colour literal in .tsx/.css outside tokens.css", () => {
    const paths = Object.keys(sources);
    expect(paths).toContain("/src/styles/panel.css");
    const offenders = Object.entries(sources)
      .filter(([path]) => path !== "/src/styles/tokens.css")
      .filter(([, text]) => /#[0-9a-f]{3,8}\b/i.test(text))
      .map(([path]) => path);
    expect(offenders).toEqual([]);
  });
});

describe("storage tokens and rules (SPEC-0012 AC-11)", () => {
  it.each(Object.entries(modes))("%s has the storage tokens as hex", (_, tokens) => {
    for (const name of ["--bb-storage-used", "--bb-storage-free", "--bb-storage-border"]) {
      expect(tokens[name], name).toMatch(/^#[0-9a-f]{6}$/i);
    }
  });

  it("more-contrast blocks declare the storage tokens themselves", () => {
    for (const header of [
      "@media (prefers-contrast: more) and (prefers-color-scheme: light)",
      "@media (prefers-contrast: more) and (prefers-color-scheme: dark)",
    ]) {
      expect(Object.keys(block(header))).toEqual(
        expect.arrayContaining(["--bb-storage-used", "--bb-storage-free", "--bb-storage-border"]),
      );
    }
  });

  it("storage.css: no hex, transitions on --bb-duration, more-contrast separators", () => {
    expect(storageCss).not.toMatch(/#[0-9a-f]{3,8}\b/i);
    expect(storageCss).toMatch(/transition:[^;]*var\(--bb-duration\)/);
    const more = storageCss.slice(storageCss.indexOf("@media (prefers-contrast: more)"));
    expect(more).toMatch(/\.storage-seg \+ \.storage-seg\s*\{[^}]*var\(--bb-fg\)/);
  });
});

describe("scale and motion (AC-15)", () => {
  const rootPx = (selector: string) => {
    const re = new RegExp(`${selector.replace(/[[\]"]/g, "\\$&")}\\s*\\{\\s*font-size:\\s*([\\d.]+)px`);
    return Number(re.exec(tokensCss)?.[1]);
  };
  const rem = (name: string) => Number(new RegExp(`--text-${name}:\\s*([\\d.]+)rem`).exec(tokensCss)?.[1]);

  it("root sizes are 15 / 17.25 / 19.5 px", () => {
    expect(rootPx("html")).toBe(15);
    expect(rootPx('html[data-text-size="large"]')).toBe(17.25);
    expect(rootPx('html[data-text-size="xlarge"]')).toBe(19.5);
  });

  it("secondary ≥ 13 px and verdict 28–32 px at normal", () => {
    expect(rem("secondary") * 15).toBeGreaterThanOrEqual(13);
    const verdict = rem("verdict") * 15;
    expect(verdict).toBeGreaterThanOrEqual(28);
    expect(verdict).toBeLessThanOrEqual(32);
  });

  it("applyTextSize sets the attribute", () => {
    applyTextSize("xlarge");
    expect(document.documentElement.dataset.textSize).toBe("xlarge");
    applyTextSize("normal");
    expect(document.documentElement.dataset.textSize).toBe("normal");
  });

  it("--bb-duration is 0ms under reduced motion", () => {
    expect(block("@media (prefers-reduced-motion: reduce)")["--bb-duration"]).toBe("0ms");
    expect(light["--bb-duration"]).toBe("160ms");
  });
});
