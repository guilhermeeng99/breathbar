import { describe, expect, it } from "vitest";
import { flatten } from "../../src/lib/locale-parity";
import critical from "../../src-tauri/icons/source/tray/tray-critical.svg?raw";
import criticalDisk from "../../src-tauri/icons/source/tray/tray-critical-disk.svg?raw";
import strained from "../../src-tauri/icons/source/tray/tray-strained.svg?raw";
import ok from "../../src-tauri/icons/source/tray/tray-template.svg?raw";
import siteWorkflow from "../../.github/workflows/site.yml?raw";
import readme from "../../README.md?raw";
import previewLib from "../../scripts/preview/lib.sh?raw";
import copy from "../copy.json";
import template from "../index.html?raw";
import preview from "../preview.json";
import { escapeHtml } from "../src/escape";
import storyCss from "../src/story.css?raw";
import styles from "../src/styles.css?raw";
import { SYSTEMS } from "../src/system";
import { inlineGlyph, previewLinks, REPO, renderPage } from "./render";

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

describe("the story (SPEC-0037)", () => {
  const scene = (id: string) => doc.querySelector(`[data-scene="${id}"]`);

  it("ends with the same invitation it begins with (AC-11)", () => {
    for (const id of ["hero", "bar"]) {
      const install = scene(id)?.querySelector(".button--primary");
      expect(install?.getAttribute("href"), id).toBe("#install");
      expect(install?.textContent, id).toBe(copy.hero.install);
      expect(scene(id)?.querySelector(".facts")?.textContent, id).toBe(copy.hero.facts);
    }
    expect([...doc.querySelectorAll("[data-scene]")].at(-1)).toBe(scene("bar"));
  });

  it("has its screen layouts in a style sheet that paper never gets (AC-13)", () => {
    expect(styles).toContain('@import "./story-screen.css" screen;');
    expect(storyCss).not.toMatch(/\.js\b|\.motion\b/);
  });
});

describe("three systems (SPEC-0036)", () => {
  const block = (system: string) => doc.querySelector(`#install-${system}`);
  const hrefs = (system: string) => [...(block(system)?.querySelectorAll("a") ?? [])].map((a) => a.getAttribute("href"));

  it("speaks of the Mac only where it means the Mac (AC-1)", () => {
    // Sentences that are about a Mac, or that name the three systems.
    const allowed =
      /^(mac\.|meta\.description$|hero\.facts$|demo\.(note|tryQuit|noscript)$|noise\.body$|bar\.body$|honest\.dataText$|faq\.(systemsA|safeQ|safeA|slowA|fdaA|removeAHtml)$|footer\.independent$)/;
    const word = /\b(Macs?|macOS|Apple|menu bar|Finder|Trash|Terminal|Activity Monitor|Dock)\b/;
    const wrong = [...flatten(copy)].filter(([key, text]) => word.test(String(text)) && !allowed.test(key));
    expect(wrong).toEqual([]);
    for (const text of [copy.meta.description, copy.hero.facts, copy.bar.body, copy.faq.systemsA]) {
      for (const name of [/\bMacs?\b/, /\bWindows\b/, /\bLinux\b/]) expect(text).toMatch(name);
    }
  });

  it("has a block and a choice for each system (AC-2)", () => {
    const choices = [...doc.querySelectorAll<HTMLInputElement>('input[name="system"]')].map((radio) => radio.value);
    expect(choices).toEqual([...SYSTEMS]);
    for (const system of SYSTEMS) expect(block(system)?.querySelector("h3")?.textContent).toBe(copy[system].name);
    // Only main.ts chooses one: without it nothing may be hidden.
    expect(doc.documentElement.dataset.system).toBeUndefined();
  });

  it("leads to the files of preview.json, named as collect.sh wants them (AC-3)", () => {
    const names = /printf '(Breathbar_.*)\\n'/.exec(previewLib.split("package_names()")[1] ?? "")?.[1]?.split("\\n") ?? [];
    expect(names).toHaveLength(3);
    const files = names.map((name) => `${REPO}/releases/download/${preview.tag}/${name.replace("%s", preview.version)}`);
    expect([...hrefs("windows"), ...hrefs("linux")].filter((href) => href?.includes("/download/")).sort()).toEqual(files.sort());
    for (const system of ["windows", "linux"]) expect(hrefs(system)).toContain(`${REPO}/releases/tag/${preview.tag}`);
  });

  it("refuses a tag and a version that are not one preview (AC-3)", () => {
    expect(previewLinks({ tag: "preview-12", version: "1.1.0-preview.12" })["page.fileDeb"]).toMatch(/_1\.1\.0-preview\.12_amd64\.deb$/);
    for (const [tag, version] of [
      ["v1.0.1", "1.0.1"],
      ["preview-3", "1.0.1"],
      ["preview-3", "1.0.1-preview.4"],
      ["preview-3", "1.0.1-preview.13"],
      ["preview-0", "1.0.1-preview.0"],
      ['preview-3"', '1.0.1-preview.3"'],
    ] as const) {
      expect(() => previewLinks({ tag, version })).toThrow(/not one preview/);
    }
  });

  it("is published only after the downloads answer (AC-4)", () => {
    const steps = siteWorkflow.split("\n").filter((line) => line.includes("- run:"));
    const guard = steps.findIndex((line) => line.endsWith("bash scripts/preview/check-site.sh"));
    expect(guard).toBeGreaterThanOrEqual(0);
    expect(steps.findIndex((line) => line.includes("site:build"))).toBeGreaterThan(guard);
  });

  it("says what the preview is, and leads to the check of the file (AC-5)", () => {
    for (const system of ["windows", "linux"] as const) {
      const text = block(system)?.textContent ?? "";
      expect(text).toContain("This is a preview");
      expect(text).toContain("not yet tried on a real computer");
      expect(text).toMatch(/no paid certificate|not signed/);
      expect(text).toContain("doesn't update itself");
      expect(hrefs(system)).toContain(`${REPO}/blob/main/docs/install-${system}.md#1-download-and-check`);
      expect(text).not.toMatch(/turn (it|this|[\w ]+) off|disable/i);
    }
    expect(copy.windows.why).toMatch(/If the file came from this page and the check matched, choose More info, then Run anyway/);
  });

  it("is where the README sends people, so a new preview changes one file (§3.3)", () => {
    const ids = [...doc.querySelectorAll("[id]")].map((el) => el.id);
    const anchors = [...readme.matchAll(/github\.io\/breathbar\/#([\w-]+)/g)].map((match) => match[1] ?? "");
    expect(anchors).toEqual(expect.arrayContaining(["install-windows", "install-linux"]));
    expect(anchors.filter((id) => !ids.includes(id))).toEqual([]);
    expect(readme).not.toMatch(/releases\/(download|tag)\/|preview-\d|preview\.\d/);
  });
});

describe("rendering", () => {
  it("fails on an unknown key instead of shipping a hole", () => {
    expect(() => renderPage("{{nope.key}}", copy, glyphs)).toThrow(/unknown key/);
    expect(() => renderPage("{{glyph.nope}}", copy, glyphs)).toThrow(/unknown glyph/);
    expect(() => renderPage("{{x.aHtml}}", { x: { aHtml: "{{page.nope}}" } }, glyphs)).toThrow(/unknown key/);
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
