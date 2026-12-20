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
