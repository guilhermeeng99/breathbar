import { describe, expect, it } from "vitest";
import idle from "../../.github/workflows/measure-idle.yml?raw";
import preview from "../../.github/workflows/preview.yml?raw";

/**
 * SPEC-0035 AC-8: the workflows for the previews hold no secret, change nothing on
 * GitHub, and run only code with a fixed version. Read as text, without the comments.
 */
const FILES = [
  ["preview.yml", preview],
  ["measure-idle.yml", idle],
] as const;

const lines = (text: string) => text.split(/\r?\n/).map((line) => line.replace(/(^|\s)#.*$/, "").trimEnd());

/** The lines below a key at the left edge, without the empty ones. */
function block(text: string, key: string): string[] {
  const all = lines(text).filter((line) => line !== "");
  const start = all.indexOf(`${key}:`);
  expect(start, `the key ${key}`).toBeGreaterThanOrEqual(0);
  const rest = all.slice(start + 1);
  const end = rest.findIndex((line) => !line.startsWith(" "));
  return end === -1 ? rest : rest.slice(0, end);
}

describe.each(FILES)("%s", (_name, text) => {
  const code = lines(text).join("\n");

  it("starts only by hand", () => {
    expect(block(text, "on")).toEqual(["  workflow_dispatch: {}"]);
    expect(code.match(/^on:/gm)).toHaveLength(1);
  });

  it("may only read the repository", () => {
    expect(block(text, "permissions")).toEqual(["  contents: read"]);
    // No job gives itself more.
    expect(code.match(/permissions/g)).toHaveLength(1);
    expect(code).not.toMatch(/\bwrite\b/);
  });

  it("has no secret and no environment", () => {
    expect(code).not.toMatch(/secrets/i);
    expect(code).not.toMatch(/github\.token|GITHUB_TOKEN|GH_TOKEN/);
    expect(code).not.toMatch(/^\s*environment:/m);
  });

  it("names every action and image by its content", () => {
    const uses = [...code.matchAll(/\buses:\s*(\S+)/g)].map((m) => m[1]);
    expect(uses.length).toBeGreaterThan(0);
    for (const action of uses) expect(action).toMatch(/^[\w.-]+\/[\w.-]+@[0-9a-f]{40}$/);
    const images = [...code.matchAll(/\b(?:container|image):\s*(\S*)/g)].map((m) => m[1]);
    for (const image of images) expect(image).toMatch(/^[\w./-]+:[\w.-]+@sha256:[0-9a-f]{64}$/);
  });

  it("makes no tag and no release", () => {
    expect(code).not.toMatch(/\bgh\s+(release|api)\b/);
    expect(code).not.toMatch(/\bgit\s+(tag|push)\b/);
    expect(code).not.toMatch(/latest\.json|prerelease\.sh/);
    expect(code).not.toMatch(/releases/);
  });

  it("uses no cache", () => {
    expect(code).not.toMatch(/actions\/cache|cache-workspaces/);
    const count = (pattern: RegExp) => code.match(pattern)?.length ?? 0;
    expect(count(/oven-sh\/setup-bun@/g)).toBe(count(/^\s+no-cache: true$/gm));
    expect(count(/actions\/setup-node@/g)).toBe(count(/^\s+package-manager-cache: false$/gm));
    expect(count(/setup-rust-toolchain@/g)).toBe(count(/^\s+cache: false$/gm));
  });
});

it("preview.yml builds and checks Linux on the same image", () => {
  const images = [...preview.matchAll(/container:\s*(\S+)/g)].map((m) => m[1]);
  expect(images).toHaveLength(2);
  expect(new Set(images).size).toBe(1);
});

it("preview.yml collects only after every check", () => {
  expect(preview).toMatch(/needs: \[windows, linux, check-linux\]/);
});
