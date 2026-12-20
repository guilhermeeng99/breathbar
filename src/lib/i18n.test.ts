import { describe, expect, it, vi } from "vitest";
import { createTranslator, interpolate, pickLocale } from "./i18n";

describe("pickLocale", () => {
  it.each([
    [["pt-BR"], "pt-BR"],
    [["pt-PT"], "pt-BR"],
    [["pt"], "pt-BR"],
    [["PT-br", "en"], "pt-BR"],
    [["en-US", "pt-BR"], "en"],
    [["fr"], "en"],
    [["ptx"], "en"],
    [[], "en"],
  ] as const)("%j → %s", (languages, expected) => {
    expect(pickLocale(languages)).toBe(expected);
  });
});

describe("createTranslator", () => {
  it("returns the string for a nested key", () => {
    expect(createTranslator("en")("panel.placeholder")).toBe(
      "Coming soon: how your Mac is doing.",
    );
    expect(createTranslator("pt-BR")("panel.placeholder")).toBe(
      "Em breve: como está o seu Mac.",
    );
  });

  it("replaces placeholders through the translator", () => {
    const t = createTranslator("en", { greet: "Hi {name}, {count} apps" });
    expect(t("greet", { name: "Ana", count: 2 })).toBe("Hi Ana, 2 apps");
  });

  it.each(["__proto__", "constructor", "hasOwnProperty", "__proto__.__proto__.x", "app.name.length"])(
    "treats the inherited or non-string path %s as missing",
    (key) => {
      const error = vi.spyOn(console, "error").mockImplementation(() => {});
      expect(createTranslator("en")(key)).toBe(key);
      expect(error).toHaveBeenCalledOnce();
    },
  );

  it("ignores vars for a string without placeholders", () => {
    expect(createTranslator("en")("app.name", { app: "Chrome" })).toBe("Breathbar");
  });

  it("returns the key and logs an error when the key is missing", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    expect(createTranslator("en")("does.not.exist")).toBe("does.not.exist");
    expect(error).toHaveBeenCalledOnce();
  });

  it("treats a key that points at a group as missing", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    expect(createTranslator("en")("panel")).toBe("panel");
    expect(error).toHaveBeenCalledOnce();
  });
});

describe("interpolate", () => {
  it("replaces every known placeholder", () => {
    expect(interpolate("{app} uses {size} ({app})", { app: "Chrome", size: "6,1 GB" })).toBe(
      "Chrome uses 6,1 GB (Chrome)",
    );
  });

  it("formats numbers and keeps unknown placeholders", () => {
    expect(interpolate("{count} apps, {missing}", { count: 3 })).toBe("3 apps, {missing}");
  });

  it("does not read inherited properties", () => {
    expect(interpolate("{toString}", {})).toBe("{toString}");
  });
});
