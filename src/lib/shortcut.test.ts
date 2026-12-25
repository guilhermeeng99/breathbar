import { describe, expect, it } from "vitest";
import { isCommand } from "./shortcut";

const keys = (held: string) => ({
  metaKey: held.includes("meta"),
  ctrlKey: held.includes("ctrl"),
  altKey: held.includes("alt"),
});

describe("the key of a shortcut (SPEC-0033 AC-10)", () => {
  it("is Cmd on macOS, as before", () => {
    expect(isCommand(keys("meta"), "macos")).toBe(true);
    expect(isCommand(keys("meta alt"), "macos")).toBe(true);
    expect(isCommand(keys("ctrl"), "macos")).toBe(false);
    expect(isCommand(keys(""), "macos")).toBe(false);
    // The tests and the browser preview are macOS (SPEC-0030 §3.5).
    expect(isCommand(keys("meta"))).toBe(true);
  });

  it.each(["windows", "linux"] as const)("is Ctrl on %s, and never AltGr", (os) => {
    expect(isCommand(keys("ctrl"), os)).toBe(true);
    expect(isCommand(keys("ctrl alt"), os)).toBe(false);
    expect(isCommand(keys("ctrl meta"), os)).toBe(false);
    expect(isCommand(keys("meta"), os)).toBe(false);
    expect(isCommand(keys("alt"), os)).toBe(false);
    expect(isCommand(keys(""), os)).toBe(false);
  });
});
