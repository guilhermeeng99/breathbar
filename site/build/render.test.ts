import { describe, expect, it } from "vitest";
import { compareLocales, flatten } from "../../src/lib/locale-parity";
import critical from "../../src-tauri/icons/source/tray/tray-critical.svg?raw";
import criticalDisk from "../../src-tauri/icons/source/tray/tray-critical-disk.svg?raw";
import strained from "../../src-tauri/icons/source/tray/tray-strained.svg?raw";
import ok from "../../src-tauri/icons/source/tray/tray-template.svg?raw";
import en from "../locales/en.json";
import ptBR from "../locales/pt-BR.json";
import template from "../page.html?raw";
import { escapeHtml, inlineGlyph, renderPage } from "./render";

const glyphs = { ok, strained, critical, "critical-disk": criticalDisk };
const pages = { en: renderPage(template, "en", en, glyphs), "pt-BR": renderPage(template, "pt-BR", ptBR, glyphs) };

describe("site catalogs (SPEC-0028 AC-2)", () => {
  it("match key by key", () => {
    expect(compareLocales({ en, "pt-BR": ptBR })).toEqual([]);
  });

  it("have no string the page does not use", () => {
    const unused = [...flatten(en).keys()].filter((key) => !template.includes(`{{${key}}}`));
    expect(unused).toEqual([]);
  });
});

describe.each(["en", "pt-BR"] as const)("page in %s", (locale) => {
  const doc = new DOMParser().parseFromString(pages[locale], "text/html");

  it("is complete and in its language", () => {
    expect(pages[locale]).not.toContain("{{");
    expect(doc.documentElement.lang).toBe(locale);
    expect(doc.querySelectorAll("h1")).toHaveLength(1);
  });

  it("loads nothing from another site (SPEC-0028 AC-6)", () => {
    const loaded = [...doc.querySelectorAll("script[src], img[src], iframe, link[rel=stylesheet], link[rel=icon]")];
    const urls = loaded.map((el) => el.getAttribute("src") ?? el.getAttribute("data-src") ?? el.getAttribute("href"));
    expect(urls.length).toBeGreaterThan(3);
    expect(urls.filter((url) => !url?.startsWith("/") || url.startsWith("//"))).toEqual([]);
  });

  it("writes the sample numbers in its language", () => {
    expect(doc.querySelector(".before tbody")?.textContent).toContain(locale === "en" ? "1.12 GB" : "1,12 GB");
  });

  it("has unique ids and links that resolve inside the page", () => {
    const ids = [...doc.querySelectorAll("[id]")].map((el) => el.id);
    expect(new Set(ids).size).toBe(ids.length);
    const anchors = [...doc.querySelectorAll('a[href^="#"]')].map((a) => a.getAttribute("href")?.slice(1));
    expect(anchors.filter((id) => !ids.includes(id ?? ""))).toEqual([]);
  });

  it("offers the README's install command", () => {
    expect(doc.querySelector("#command")?.textContent).toBe(
      "curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash",
    );
  });
});

describe("rendering", () => {
  it("fails on an unknown key instead of shipping a hole", () => {
    expect(() => renderPage("{{nope.key}}", "en", en, glyphs)).toThrow(/unknown key/);
    expect(() => renderPage("{{glyph.nope}}", "en", en, glyphs)).toThrow(/unknown glyph/);
  });

  it("escapes text", () => {
    expect(escapeHtml(`<a href="x">&`)).toBe("&lt;a href=&quot;x&quot;&gt;&amp;");
  });

  it("gives inlined glyphs one colour and unique mask ids", () => {
    const svg = inlineGlyph(criticalDisk, 7);
    expect(svg).toContain('aria-hidden="true"');
    expect(svg).toContain("currentColor");
    expect(svg).not.toMatch(/id="gap"|url\(#gap\)|<!--/);
  });
});
