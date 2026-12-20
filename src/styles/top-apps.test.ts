import { describe, expect, it } from "vitest";
import css from "./top-apps.css?raw";

/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const body = new RegExp(`(?:^|\\n)${escaped}\\s*\\{([^}]*)\\}`).exec(css)?.[1];
  if (body === undefined) throw new Error(`no rule ${selector}`);
  return body;
}

describe("top-apps.css hit targets (NFR-5)", () => {
  it("each switch segment (the clickable label) is at least --bb-hit tall", () => {
    expect(rule(".apps-switch-option")).toMatch(/min-height:\s*var\(--bb-hit\);/);
  });

  it("row disclosure buttons are at least --bb-hit tall", () => {
    expect(rule(".apps-head")).toMatch(/min-height:\s*var\(--bb-hit\);/);
  });
});
