import { describe, expect, it } from "vitest";
import { createTranslator } from "./i18n";
import { markOs, OS, osFrom } from "./os";

describe("the system of the build (SPEC-0030 §3.5)", () => {
  it("is macOS unless the Tauri CLI says Windows or Linux", () => {
    expect(osFrom("windows")).toBe("windows");
    expect(osFrom("linux")).toBe("linux");
    for (const other of ["darwin", "macos", "Windows", "", undefined, null, 1]) {
      expect(osFrom(other)).toBe("macos");
    }
    expect(OS).toBe("macos");
  });

  it("marks the page only outside macOS", () => {
    const root = document.createElement("html");
    markOs("macos", root);
    expect(root.outerHTML).toBe("<html></html>");
    markOs("windows", root);
    expect(root.dataset.os).toBe("windows");
  });

  const catalog = {
    app: { mac: "Your {name}", same: "Same" },
    windows: { app: { mac: "Your PC, {name}" } },
    linux: { app: { mac: "Your computer, {name}" } },
  };

  it("Windows and Linux use their own text, then the base one", () => {
    const text = (os: "macos" | "windows" | "linux", key: string) =>
      createTranslator("en", catalog, os)(key, { name: "x" });
    expect(text("macos", "app.mac")).toBe("Your x");
    expect(text("windows", "app.mac")).toBe("Your PC, x");
    expect(text("linux", "app.mac")).toBe("Your computer, x");
    for (const os of ["macos", "windows", "linux"] as const) {
      expect(text(os, "app.same")).toBe("Same");
    }
  });
});
