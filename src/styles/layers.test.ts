import { describe, expect, it } from "vitest";
import stylesCss from "@/styles.css?raw";
import panelCss from "./panel.css?raw";

/**
 * Code review: unlayered rules beat every Tailwind layer, so a utility in a
 * primitive's `className` (e.g. `<Button className="text-body">`) did nothing
 * for a property `.bb-button` already sets. panel.css must sit in
 * `@layer components`, below `@layer utilities` (SPEC-0009 §3.13).
 */
describe("cascade layers", () => {
  const imports = [...stylesCss.matchAll(/^@import\s+"([^"]+)"([^;]*);/gm)].map((m) => ({
    path: m[1] ?? "",
    rest: (m[2] ?? "").trim(),
  }));

  it("imports panel.css into the components layer, after tailwindcss", () => {
    const tw = imports.findIndex((i) => i.path === "tailwindcss");
    const panel = imports.findIndex((i) => i.path.endsWith("panel.css"));
    expect(tw).toBe(0);
    expect(panel).toBeGreaterThan(tw);
    expect(imports[panel]?.rest).toBe("layer(components)");
  });

  it("panel.css declares no layer or !important of its own", () => {
    expect(panelCss).not.toMatch(/@layer/);
    expect(panelCss).not.toMatch(/!important/);
  });
});
