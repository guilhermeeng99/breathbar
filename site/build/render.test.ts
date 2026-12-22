import { describe, expect, it } from "vitest";
import { flatten } from "../../src/lib/locale-parity";
import critical from "../../src-tauri/icons/source/tray/tray-critical.svg?raw";
import criticalDisk from "../../src-tauri/icons/source/tray/tray-critical-disk.svg?raw";
import strained from "../../src-tauri/icons/source/tray/tray-strained.svg?raw";
import ok from "../../src-tauri/icons/source/tray/tray-template.svg?raw";
import copy from "../copy.json";
import template from "../index.html?raw";
import { escapeHtml, inlineGlyph, renderPage } from "./render";

const glyphs = { ok, strained, critical, "critical-disk": criticalDisk };
const page = renderPage(template, copy, glyphs);
const doc = new DOMParser().parseFromString(page, "text/html");

describe("site copy (SPEC-0028 AC-2)", () => {
  it("has no string the page does not use", () => {
    const unused = [...flatten(copy).keys()].filter((key) => !template.includes(`{{${key}}}`));
    expect(unused).toEqual([]);
  });
});

describe("page", () => {
  it("is complete, in English and links to no other language", () => {
    expect(page).not.toContain("{{");
    expect(doc.documentElement.lang).toBe("en");
    expect(page).not.toMatch(/pt-BR|portugu/i);
    expect(doc.querySelectorAll("h1")).toHaveLength(1);
  });

  it("loads nothing from another site (SPEC-0028 AC-6)", () => {
    const loaded = [...doc.querySelectorAll("script[src], img[src], iframe, link[rel=stylesheet], link[rel=icon]")];
    const urls = loaded.map((el) => el.getAttribute("src") ?? el.getAttribute("data-src") ?? el.getAttribute("href"));
    expect(urls.length).toBeGreaterThan(3);
    expect(urls.filter((url) => !url?.startsWith("/") || url.startsWith("//"))).toEqual([]);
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
    expect(() => renderPage("{{nope.key}}", copy, glyphs)).toThrow(/unknown key/);
    expect(() => renderPage("{{glyph.nope}}", copy, glyphs)).toThrow(/unknown glyph/);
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
