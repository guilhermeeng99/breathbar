// The one Node API the site's build uses, typed here instead of adding
// @types/node to a browser-only tsconfig (as src/test/node-child-process.d.ts).
declare module "node:fs" {
  export function readFileSync(path: URL, encoding: "utf8"): string;
}
