import { describe, expect, it } from "vitest";
import css from "./storage.css?raw";

/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const body = new RegExp(`(?:^|\\n)${escaped}\\s*\\{([^}]*)\\}`).exec(css)?.[1];
  if (body === undefined) throw new Error(`no rule ${selector}`);
  return body;
}

describe("storage.css scan line (SPEC-0011 no layout shift)", () => {
  it("keeps the scan line at least --bb-hit tall while the button is hidden", () => {
    expect(rule(".scan-line")).toMatch(/min-height:\s*var\(--bb-hit\);/);
  });

  it("hides the running scan button out of flow, so only the line's min-height holds the height", () => {
    expect(rule('.scan-button[aria-disabled="true"]:not(:focus-visible)')).toMatch(
      /position:\s*absolute;/,
    );
  });
});

describe("storage.css card look (SPEC-0025 §3.2)", () => {
  it("has no bar, legend, headline or old category-list rules left (the app rows' grid instead)", () => {
    for (const gone of [
      ".storage-bar",
      ".storage-seg",
      ".storage-legend",
      ".storage-swatch",
      ".storage-details-toggle",
      ".storage-headline",
      ".cat-",
      ".cat {",
    ]) {
      expect(css).not.toContain(gone);
    }
  });

  it("puts the Finder button in the chevron column without widening it", () => {
    const reveal = rule(".storage-reveal");
    expect(reveal).toMatch(/grid-column:\s*5;/);
    expect(reveal).toMatch(/margin-inline:\s*calc\(\(0\.875rem - var\(--bb-hit\)\) \/ 2\);/);
  });
});
