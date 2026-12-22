import type { Catalog, Locale } from "../../src/lib/i18n";
import { flatten } from "../../src/lib/locale-parity";

/** Pure page rendering (SPEC-0028 §3.2), used by the Vite plugin and the tests. */
export const ORIGIN = "https://guilhermeeng99.github.io";
export const BASE = "/breathbar/";
export const REPO = "https://github.com/guilhermeeng99/breathbar";
export const COMMAND =
  "curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash";

const PATHS: Record<Locale, string> = { en: BASE, "pt-BR": `${BASE}pt-BR/` };
const GUIDES: Record<Locale, string> = { en: "docs/install.md", "pt-BR": "docs/install.pt-BR.md" };

export type Glyphs = Readonly<Record<string, string>>;

export function escapeHtml(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

/** Values the page needs beyond its catalog, as `page.*`. */
export function pageVars(locale: Locale): Record<string, string> {
  const other: Locale = locale === "en" ? "pt-BR" : "en";
  return {
    "page.lang": locale,
    "page.ogLocale": locale === "en" ? "en_US" : "pt_BR",
    "page.path": PATHS[locale],
    "page.url": ORIGIN + PATHS[locale],
    "page.urlEn": ORIGIN + PATHS.en,
    "page.urlPt": ORIGIN + PATHS["pt-BR"],
    "page.otherLang": other,
    "page.otherPath": PATHS[other],
    "page.repo": REPO,
    "page.guide": `${REPO}/blob/main/${GUIDES[locale]}`,
    "page.command": COMMAND,
  };
}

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
 * markup from our own catalogs. An unknown key throws: a page never ships with
 * a hole.
 */
export function renderPage(template: string, locale: Locale, catalog: Catalog, glyphs: Glyphs): string {
  const values = new Map<string, unknown>([
    ...flatten(catalog as Parameters<typeof flatten>[0]),
    ...Object.entries(pageVars(locale)),
  ]);
  let id = 0;
  return template.replace(/\{\{([\w.-]+)\}\}/g, (_, key: string) => {
    if (key.startsWith("glyph.")) {
      const svg = glyphs[key.slice("glyph.".length)];
      if (svg === undefined) throw new Error(`page.html: unknown glyph "${key}"`);
      return inlineGlyph(svg, ++id);
    }
    // Sample numbers of the page, with the language's decimal separator.
    if (key.startsWith("number.")) {
      const number = key.slice("number.".length);
      return locale === "en" ? number : number.replace(".", ",");
    }
    const value = values.get(key);
    if (typeof value !== "string") throw new Error(`page.html: unknown key "${key}" (${locale})`);
    return key.endsWith("Html") ? value : escapeHtml(value);
  });
}
