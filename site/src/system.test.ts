import { describe, expect, it } from "vitest";
import { isSystem, systemOfBrowser, systemOfHash } from "./system";

const agent = (system: string) => `Mozilla/5.0 (${system}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36`;

describe("the first system shown (SPEC-0036 AC-2)", () => {
  it.each([
    [agent("Windows NT 10.0; Win64; x64"), "windows"],
    ["Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:145.0) Gecko/20100101 Firefox/145.0", "windows"],
    [agent("X11; Linux x86_64"), "linux"],
    ["Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:145.0) Gecko/20100101 Firefox/145.0", "linux"],
    ["Mozilla/5.0 (Wayland; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15", "linux"],
    [agent("Macintosh; Intel Mac OS X 10_15_7"), "mac"],
    [agent("X11; CrOS x86_64 14541.0.0"), "mac"],
    ["Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36", "mac"],
    ["Mozilla/5.0 (Android 15; Mobile; rv:145.0) Gecko/145.0 Firefox/145.0", "mac"],
    ["Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148", "mac"],
    ["", "mac"],
  ])("%s", (userAgent, system) => {
    expect(systemOfBrowser(userAgent)).toBe(system);
  });

  it("reads the system of a link, and nothing else", () => {
    expect(systemOfHash("#install-windows")).toBe("windows");
    expect(systemOfHash("#install-linux")).toBe("linux");
    expect(systemOfHash("#install-mac")).toBe("mac");
    for (const hash of ["", "#install", "#faq", "#install-beos", "#install-windows-10", "#install-constructor"]) {
      expect(systemOfHash(hash)).toBeNull();
    }
    expect(isSystem("toString")).toBe(false);
  });
});
