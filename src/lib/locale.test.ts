import { invoke } from "@tauri-apps/api/core";
import { describe, expect, it, vi } from "vitest";
import { loadLocale } from "./locale";

describe("loadLocale", () => {
  it.each(["pt-BR", "en"] as const)("returns %s from get_locale", async (locale) => {
    vi.mocked(invoke).mockResolvedValueOnce(locale);
    await expect(loadLocale(["fr"])).resolves.toBe(locale);
    expect(invoke).toHaveBeenCalledWith("get_locale");
  });

  it("falls back to pickLocale when the call is rejected", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValueOnce(new Error("no IPC"));
    await expect(loadLocale(["pt-PT"])).resolves.toBe("pt-BR");
    expect(error).toHaveBeenCalledOnce();
  });

  it.each(["fr", null, 42])("falls back to pickLocale for %j", async (value) => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    vi.mocked(invoke).mockResolvedValueOnce(value);
    await expect(loadLocale(["en-US"])).resolves.toBe("en");
    expect(error).toHaveBeenCalledOnce();
  });
});

// Every non-test source file under src/, as text (Vite's glob; no Node types).
const sources = import.meta.glob<string>(["/src/**/*.{ts,tsx}", "!**/*.test.{ts,tsx}"], {
  query: "?raw",
  import: "default",
  eager: true,
});

describe("get_locale callers", () => {
  it("only locale.ts calls get_locale, so no React effect can call it", () => {
    const callers = Object.entries(sources)
      .filter(([, text]) => text.includes('"get_locale"'))
      .map(([path]) => path);
    expect(Object.keys(sources)).toContain("/src/main.tsx");
    expect(callers).toEqual(["/src/lib/locale.ts"]);
  });
});
