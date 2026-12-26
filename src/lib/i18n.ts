import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { OS, type Os } from "./os";

export type Locale = "pt-BR" | "en";

export type Catalog = { readonly [key: string]: string | Catalog };

const catalogs: Record<Locale, Catalog> = { "pt-BR": ptBR, en };

/**
 * Picks the app language from the user's preferred languages (most preferred
 * first). Only the first entry counts: Portuguese of any region → pt-BR,
 * anything else → English (FR-61, SPEC-0001 §3.8).
 */
export function pickLocale(languages: readonly string[]): Locale {
  const first = languages[0]?.toLowerCase() ?? "";
  return first === "pt" || first.startsWith("pt-") ? "pt-BR" : "en";
}

function lookup(catalog: Catalog, key: string): string | undefined {
  let node: string | Catalog | undefined = catalog;
  for (const part of key.split(".")) {
    // Own properties only: keys like "__proto__" or "constructor" must count as missing.
    if (node === null || typeof node !== "object" || !Object.hasOwn(node, part)) return undefined;
    node = node[part];
  }
  return typeof node === "string" ? node : undefined;
}

export type Vars = Readonly<Record<string, string | number>>;

export type Translate = (key: string, vars?: Vars) => string;

/** Replaces `{name}` placeholders; unknown placeholders are left as they are. */
export function interpolate(text: string, vars: Vars): string {
  return text.replace(/\{(\w+)\}/g, (match, name: string) =>
    Object.hasOwn(vars, name) ? String(vars[name]) : match,
  );
}

/**
 * Returns a translator for one locale (the catalog and the system can be
 * injected for tests). Windows and Linux may have their own text for a key
 * (SPEC-0030 §3.5); macOS always uses the base one.
 * `{name}` placeholders are replaced from
 * `vars`. A missing key returns the key itself and logs an error, so gaps are
 * visible instead of silently blank.
 */
export function createTranslator(
  locale: Locale,
  catalog: Catalog = catalogs[locale],
  os: Os = OS,
): Translate {
  return (key, vars) => {
    const own = os === "macos" ? undefined : lookup(catalog, `${os}.${key}`);
    const text = own ?? lookup(catalog, key);
    if (text === undefined) {
      console.error(`i18n: missing key "${key}" in locale ${locale}`);
      return key;
    }
    return vars ? interpolate(text, vars) : text;
  };
}
