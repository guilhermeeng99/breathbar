import { flatten } from "../../src/lib/locale-parity";

/** Pure page rendering (SPEC-0028 §3.2), used by the Vite plugin and the tests. */
export const ORIGIN = "https://guilhermeeng99.github.io";
export const BASE = "/breathbar/";
export const REPO = "https://github.com/guilhermeeng99/breathbar";
export const COMMAND =
  "curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash";

export type Glyphs = Readonly<Record<string, string>>;

export function escapeHtml(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

/** Values the page needs beyond its copy, as `page.*`. */
const PAGE: Readonly<Record<string, string>> = {
  "page.path": BASE,
  "page.url": ORIGIN + BASE,
  "page.repo": REPO,
  "page.guide": `${REPO}/blob/main/docs/install.md`,
  "page.command": COMMAND,
};

/** The app's menu bar SVG, inline: one colour (`currentColor`), unique ids. */
export function inlineGlyph(svg: string, id: number): string {
  return svg
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/(fill|stroke)="#(?!FFFFFF|000000"\/>)[0-9A-Fa-f]{3,6}"/g, '$1="currentColor"')
    .replace(/id="gap"/g, `id="gap-${id}"`)
    .replace(/url\(#gap\)/g, `url(#gap-${id})`)
    .replace(/<svg /, '<svg aria-hidden="true" focusable="false" ')
    .replace(/\s*\n\s*/g, " ")
    .trim();
}

/**
 * Replaces every `{{key}}`. Text is escaped; keys ending in `Html` are trusted
 * markup from copy.json. An unknown key throws: a page never ships with
 * a hole.
 */
export function renderPage(template: string, copy: Parameters<typeof flatten>[0], glyphs: Glyphs): string {
  const values = new Map<string, unknown>([...flatten(copy), ...Object.entries(PAGE)]);
  let id = 0;
  return template.replace(/\{\{([\w.-]+)\}\}/g, (_, key: string) => {
    if (key.startsWith("glyph.")) {
      const svg = glyphs[key.slice("glyph.".length)];
      if (svg === undefined) throw new Error(`index.html: unknown glyph "${key}"`);
      return inlineGlyph(svg, ++id);
    }
    const value = values.get(key);
    if (typeof value !== "string") throw new Error(`index.html: unknown key "${key}"`);
    return key.endsWith("Html") ? value : escapeHtml(value);
  });
}
