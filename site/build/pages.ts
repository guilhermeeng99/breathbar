import { readFileSync } from "node:fs";
import type { Plugin } from "vite";
import type { Catalog, Locale } from "../../src/lib/i18n";
import { renderPage } from "./render";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
const catalog = (locale: Locale): Catalog => JSON.parse(read(`../locales/${locale}.json`)) as Catalog;
const glyph = (name: string) => read(`../../src-tauri/icons/source/tray/tray-${name}.svg`);

/** Swaps the two stub entries for `page.html` in their language (SPEC-0028 §3.2). */
export function pages(): Plugin {
  return {
    name: "breathbar-pages",
    transformIndexHtml: {
      order: "pre",
      handler(html, ctx) {
        const locale = { "/index.html": "en", "/pt-BR/index.html": "pt-BR" }[ctx.path] as Locale | undefined;
        if (!locale) return html;
        const glyphs = {
          ok: glyph("template"),
          strained: glyph("strained"),
          critical: glyph("critical"),
          "critical-disk": glyph("critical-disk"),
        };
        return renderPage(read("../page.html"), locale, catalog(locale), glyphs);
      },
    },
    configureServer(server) {
      const files = ["page.html", "locales/en.json", "locales/pt-BR.json"].map((f) => `${server.config.root}/${f}`);
      server.watcher.add(files);
      server.watcher.on("change", (file) => {
        if (files.includes(file)) server.ws.send({ type: "full-reload" });
      });
    },
  };
}
