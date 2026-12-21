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
  it("row disclosure buttons are at least --bb-hit tall", () => {
    expect(rule(".apps-head")).toMatch(/min-height:\s*var\(--bb-hit\);/);
  });

  it("the mute switch's label is at least --bb-hit tall", () => {
    expect(rule(".mute-toggle-label")).toMatch(/min-height:\s*var\(--bb-hit\);/);
  });
});

describe("top-apps.css look (SPEC-0025 §3.2)", () => {
  it("bars are thin and sit on the meter track", () => {
    expect(rule(".apps-bar .bb-meter")).toMatch(/height:\s*0\.375rem;/);
  });

  it("no Memory|Processor switch styles remain (two cards instead)", () => {
    expect(css).not.toMatch(/\.apps-switch/);
  });

  it("the expanded region still hides with the hidden attribute", () => {
    expect(rule(".apps-region[hidden]")).toMatch(/display:\s*none;/);
  });

  it("aggregate rows are muted", () => {
    expect(css).toMatch(/\.apps-row--system\s*\{\s*color:\s*var\(--bb-muted\);/);
  });
});
