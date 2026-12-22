import { readFileSync } from "node:fs";
import type { Plugin } from "vite";
import { renderPage } from "./render";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
const glyph = (name: string) => read(`../../src-tauri/icons/source/tray/tray-${name}.svg`);

/** Fills the `{{key}}` holes of `index.html` from `copy.json` (SPEC-0028 §3.2). */
export function pages(): Plugin {
  return {
    name: "breathbar-pages",
    transformIndexHtml: {
      order: "pre",
      handler(html, ctx) {
        if (ctx.path !== "/index.html") return html;
        return renderPage(html, JSON.parse(read("../copy.json")) as Parameters<typeof renderPage>[1], {
          ok: glyph("template"),
          strained: glyph("strained"),
          critical: glyph("critical"),
          "critical-disk": glyph("critical-disk"),
        });
      },
    },
    configureServer(server) {
      const copy = `${server.config.root}/copy.json`;
      server.watcher.add(copy);
      server.watcher.on("change", (file) => {
        if (file === copy) server.ws.send({ type: "full-reload" });
      });
    },
  };
}
